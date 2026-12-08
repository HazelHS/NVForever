use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::path::{Component, Path, PathBuf, Prefix};
use std::sync::atomic::{AtomicU32, Ordering};

use windows_sys::Wdk::Foundation::OBJECT_ATTRIBUTES;
use windows_sys::Wdk::Storage::FileSystem::{
    NtCreateFile, FILE_CREATE, FILE_DIRECTORY_FILE, FILE_NON_DIRECTORY_FILE, FILE_OPEN, FILE_OPEN_REPARSE_POINT, FILE_SYNCHRONOUS_IO_NONALERT,
};
use windows_sys::Win32::Foundation::{
    RtlNtStatusToDosError, ERROR_ALREADY_EXISTS, GENERIC_READ, GENERIC_WRITE, OBJ_CASE_INSENSITIVE, OBJ_DONT_REPARSE, UNICODE_STRING,
};
use windows_sys::Win32::Storage::FileSystem::{
    FileDispositionInfo, FileIdInfo, FileRenameInfo, GetFileInformationByHandle, GetFileInformationByHandleEx, GetFinalPathNameByHandleW,
    SetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION, DELETE, FILE_ATTRIBUTE_NORMAL, FILE_ATTRIBUTE_REPARSE_POINT, FILE_DISPOSITION_INFO,
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_ID_INFO, FILE_READ_ATTRIBUTES, FILE_RENAME_INFO, FILE_SHARE_DELETE,
    FILE_SHARE_READ, FILE_SHARE_WRITE, SYNCHRONIZE,
};
use windows_sys::Win32::System::IO::IO_STATUS_BLOCK;

use super::{invalid, verify_archive, Acknowledged, DownloadFile, Payload, ASSET_SIZE, ASSET_URL, FOLDER_NAME, PROVIDER_DLL};
use crate::download::{body_time, fetch, http_agent};
use crate::open_shared_read;

// Open the directory itself and deny rename/delete while its children are used.
fn open_directory(path: &Path, access: u32) -> io::Result<File> {
    let dir = OpenOptions::new()
        .access_mode(access)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    check_kind(&dir, true)?;
    Ok(dir)
}

/// Open each prefix without following its last component, from the drive or share root
/// onward. Retain the handles so an ancestor cannot be renamed after its check.
fn lock_directory_chain(path: &Path) -> io::Result<Vec<File>> {
    let mut components = path.components();
    let Some(Component::Prefix(prefix)) = components.next() else {
        return Err(invalid("The ANR program folder must have a Windows volume path"));
    };
    if !matches!(
        prefix.kind(),
        Prefix::Disk(_) | Prefix::VerbatimDisk(_) | Prefix::UNC(_, _) | Prefix::VerbatimUNC(_, _)
    ) || components.next() != Some(Component::RootDir)
        || components.any(|part| !matches!(part, Component::Normal(_)))
    {
        return Err(invalid("The ANR program folder must be an absolute drive or share path"));
    }
    let mut ancestors: Vec<_> = path.ancestors().filter(|dir| dir.has_root()).collect();
    ancestors.reverse();
    let mut locked = Vec::with_capacity(ancestors.len());
    for dir in ancestors {
        let handle = match locked.last() {
            None => open_directory(dir, GENERIC_READ)?,
            Some(parent) => {
                let name = dir.file_name().ok_or_else(|| invalid("The ANR program folder has an invalid ancestor"))?;
                let handle = open_relative_name(parent, name, GENERIC_READ, SHARE_DIRECTORY, FILE_OPEN, FILE_DIRECTORY_FILE)?;
                check_kind(&handle, true)?;
                handle
            }
        };
        locked.push(handle);
    }
    Ok(locked)
}

fn check_kind(file: &File, directory: bool) -> io::Result<()> {
    let metadata = file.metadata()?;
    if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(invalid("ANR files and folders cannot be reparse points"));
    }
    if !(if directory { metadata.is_dir() } else { metadata.is_file() }) {
        return Err(invalid("Unexpected ANR file type"));
    }
    if !directory {
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        // SAFETY: file and its output struct are live for the duration of the call.
        if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
            return Err(io::Error::last_os_error());
        }
        if info.nNumberOfLinks != 1 {
            return Err(invalid("ANR files cannot be hard-linked"));
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct FileIdentity(u64, [u8; 16]);

fn file_identity(file: &File) -> io::Result<FileIdentity> {
    let mut info = FILE_ID_INFO::default();
    // SAFETY: the file stays open and the buffer matches FileIdInfo.
    if unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FileIdInfo,
            std::ptr::from_mut(&mut info).cast(),
            size_of::<FILE_ID_INFO>() as u32,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(FileIdentity(info.VolumeSerialNumber, info.FileId.Identifier))
}

fn open_relative(parent: &File, name: &str, access: u32, sharing: u32, disposition: u32, options: u32) -> io::Result<File> {
    if name.is_empty() || matches!(name, "." | "..") || name.contains(['/', '\\', ':', '\0']) {
        return Err(invalid("The ANR staging entry must be a single name"));
    }
    open_relative_name(parent, OsStr::new(name), access, sharing, disposition, options)
}

fn open_relative_name(parent: &File, name: &OsStr, access: u32, sharing: u32, disposition: u32, options: u32) -> io::Result<File> {
    let mut wide: Vec<u16> = name.encode_wide().collect();
    let length = u16::try_from(size_of_val(wide.as_slice())).map_err(io::Error::other)?;
    let name = UNICODE_STRING {
        Length: length,
        MaximumLength: length,
        Buffer: wide.as_mut_ptr(),
    };
    let attributes = OBJECT_ATTRIBUTES {
        Length: size_of::<OBJECT_ATTRIBUTES>() as u32,
        RootDirectory: parent.as_raw_handle(),
        ObjectName: &name,
        Attributes: OBJ_CASE_INSENSITIVE | OBJ_DONT_REPARSE,
        ..Default::default()
    };
    let mut handle = std::ptr::null_mut();
    let mut status_block = IO_STATUS_BLOCK::default();
    // SAFETY: the parent handle, relative name and output buffers are live for this
    // synchronous call. The name has one component, and reparses are disabled.
    let status = unsafe {
        NtCreateFile(
            &mut handle,
            access | SYNCHRONIZE,
            &attributes,
            &mut status_block,
            std::ptr::null(),
            FILE_ATTRIBUTE_NORMAL,
            sharing,
            disposition,
            options | FILE_OPEN_REPARSE_POINT | FILE_SYNCHRONOUS_IO_NONALERT,
            std::ptr::null(),
            0,
        )
    };
    #[cfg(test)]
    tests::record_native_open(attributes.RootDirectory, handle, disposition, status_block.Information);
    if status < 0 {
        // SAFETY: conversion takes the returned NTSTATUS by value.
        return Err(io::Error::from_raw_os_error(unsafe { RtlNtStatusToDosError(status) } as i32));
    }
    // SAFETY: a successful synchronous NtCreateFile returned a new owned handle.
    Ok(unsafe { File::from_raw_handle(handle) })
}

fn delete_on_close(file: &File) -> io::Result<()> {
    let mut disposition = FILE_DISPOSITION_INFO { DeleteFile: true };
    // SAFETY: the handle has DELETE access and the structure is live through the call.
    // Windows only deletes a directory this way when it is empty.
    if unsafe {
        SetFileInformationByHandle(
            file.as_raw_handle(),
            FileDispositionInfo,
            std::ptr::from_mut(&mut disposition).cast(),
            size_of::<FILE_DISPOSITION_INFO>() as u32,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn check_directory_path(directory: &File, path: &Path) -> io::Result<()> {
    check_kind(directory, true)?;
    let folder = OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    check_kind(&folder, true)?;
    if file_identity(&folder)? != file_identity(directory)? {
        return Err(invalid("The ANR staging folder changed identity"));
    }
    Ok(())
}

const FOLDER: &str = FOLDER_NAME;
const SHARE_DIRECTORY: u32 = FILE_SHARE_READ | FILE_SHARE_WRITE;

/// ANR `FG-V.B20` writes timestamped diagnostic logs (`nr_fg-YYYYMMDD-HHMMSS.log`) at the root of
/// its provider folder during runs. Allow only plain `.log` files matching that prefix at the root;
/// every DLL, executable, or other unexpected entry remains refused.
fn is_anr_runtime_log(name: &OsStr) -> bool {
    let Some(s) = name.to_str() else { return false };
    let lower = s.to_ascii_lowercase();
    lower.starts_with("nr_fg-")
        && lower.ends_with(".log")
        && lower.len() > "nr_fg-.log".len()
        && lower.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

fn staging_name() -> String {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    format!(".anr-download-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed))
}

fn canonical_path(file: &File) -> io::Result<PathBuf> {
    let mut buffer = vec![0; 260];
    loop {
        // SAFETY: the handle and writable buffer remain live for the call.
        let len = unsafe { GetFinalPathNameByHandleW(file.as_raw_handle(), buffer.as_mut_ptr(), buffer.len() as u32, 0) } as usize;
        if len == 0 {
            return Err(io::Error::last_os_error());
        }
        if len < buffer.len() {
            return Ok(OsString::from_wide(&buffer[..len]).into());
        }
        buffer.resize(len + 1, 0);
    }
}

enum Item {
    Folder(Tree),
    File(DownloadFile),
}

#[derive(Default)]
struct Tree(BTreeMap<&'static str, Node>);

struct Node {
    item: Item,
    created: Option<FileIdentity>,
}

impl Node {
    fn is_dir(&self) -> bool {
        matches!(self.item, Item::Folder(_))
    }

    fn options(&self) -> u32 {
        if self.is_dir() {
            FILE_DIRECTORY_FILE
        } else {
            FILE_NON_DIRECTORY_FILE
        }
    }

    fn check(&self, handle: &File) -> io::Result<()> {
        check_kind(handle, self.is_dir())?;
        if let Some(expected) = self.created {
            if file_identity(handle)? != expected {
                return Err(invalid("An ANR staging entry changed identity"));
            }
        }
        Ok(())
    }
}

impl Tree {
    fn expect(&mut self, path: &'static str, pin: DownloadFile) {
        if let Some((name, tail)) = path.split_once('/') {
            let node = self.0.entry(name).or_insert_with(|| Node {
                item: Item::Folder(Self::default()),
                created: None,
            });
            let Item::Folder(folder) = &mut node.item else {
                unreachable!("ANR manifest paths overlap")
            };
            folder.expect(tail, pin);
        } else {
            self.0.insert(
                path,
                Node {
                    item: Item::File(pin),
                    created: None,
                },
            );
        }
    }

    fn write(&mut self, parent: &File, payload: &[(&str, Vec<u8>)]) -> io::Result<()> {
        check_kind(parent, true)?;
        for (&name, node) in &mut self.0 {
            let dir = node.is_dir();
            let access = if dir { GENERIC_READ } else { GENERIC_WRITE | FILE_READ_ATTRIBUTES };
            let sharing = if dir { SHARE_DIRECTORY } else { 0 };
            let file = open_relative(parent, name, access | DELETE, sharing, FILE_CREATE, node.options())?;
            // If obtaining the ID fails, we can still dispose of this very handle.
            match file_identity(&file) {
                Ok(id) => node.created = Some(id),
                Err(error) => {
                    dispose(&file);
                    return Err(error);
                }
            }
            node.check(&file)?;
            match &mut node.item {
                Item::Folder(folder) => folder.write(&file, payload)?,
                Item::File(pin) => {
                    let (_, bytes) = payload
                        .iter()
                        .find(|(path, _)| *path == pin.name)
                        .ok_or_else(|| invalid("Missing ANR payload"))?;
                    (&file).write_all(bytes)?;
                    file.sync_all()?;
                }
            }
        }
        Ok(())
    }

    fn verify(&self, parent: &File, path: &Path) -> io::Result<()> {
        self.verify_inner(parent, path, true)
    }

    fn verify_inner(&self, parent: &File, path: &Path, allow_runtime_logs: bool) -> io::Result<()> {
        check_directory_path(parent, path)?;
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            let name = entry.file_name();
            if name.to_str().is_some_and(|name| self.0.contains_key(name)) {
                continue;
            }
            if allow_runtime_logs && is_anr_runtime_log(&name) {
                let file = open_relative_name(
                    parent,
                    &name,
                    FILE_READ_ATTRIBUTES,
                    FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                    FILE_OPEN,
                    FILE_NON_DIRECTORY_FILE,
                )?;
                check_kind(&file, false)?;
                continue;
            }
            return Err(invalid("The ANR folder contains an unexpected entry"));
        }
        for (&name, node) in &self.0 {
            let sharing = if node.is_dir() { SHARE_DIRECTORY } else { FILE_SHARE_READ };
            let file = open_relative(parent, name, GENERIC_READ, sharing, FILE_OPEN, node.options())?;
            node.check(&file)?;
            match &node.item {
                Item::Folder(folder) => folder.verify_inner(&file, &path.join(name), false)?,
                Item::File(pin) => {
                    let mut hash = fnv_util::sha256::Stream::new();
                    let size = io::copy(&mut file.take(pin.size + 1), &mut HashWriter(&mut hash))?;
                    if size != pin.size || crate::parse_sha256(pin.sha256) != Some(hash.finish()) {
                        return Err(invalid(format!("{} failed ANR size or SHA-256 verification", pin.name)));
                    }
                }
            }
        }
        check_directory_path(parent, path)
    }

    fn clean(&self, parent: &File) {
        if check_kind(parent, true).is_err() {
            return;
        }
        for (&name, node) in &self.0 {
            if node.created.is_none() {
                continue;
            }
            let result = open_relative(parent, name, DELETE | FILE_READ_ATTRIBUTES, 0, FILE_OPEN, node.options()).and_then(|file| {
                node.check(&file)?;
                if let Item::Folder(folder) = &node.item {
                    folder.clean(&file);
                }
                delete_on_close(&file)
            });
            match result {
                Err(error) if error.kind() != io::ErrorKind::NotFound => tracing::warn!("ANR download: could not remove staged {name}: {error}"),
                _ => {}
            }
        }
    }
}

// SHA-256 streaming adapter for bounded reads of pinned files.
struct HashWriter<'a>(&'a mut fnv_util::sha256::Stream);

impl Write for HashWriter<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.update(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn dispose(file: &File) {
    if let Err(error) = delete_on_close(file) {
        tracing::warn!("ANR download: could not remove staging entry: {error}");
    }
}

struct Stage {
    path: PathBuf,
    directory: File,
    tree: Tree,
    keep: bool,
}

impl Stage {
    fn create(program_dir: &Path, program: &File, tree: Tree) -> io::Result<Self> {
        loop {
            let name = staging_name();
            let path = program_dir.join(&name);
            fnv_install::guard_write(&path, None).map_err(io::Error::other)?;
            // Create and acquire the rename/delete guard in the same native operation.
            match open_relative(program, &name, GENERIC_READ | DELETE, SHARE_DIRECTORY, FILE_CREATE, FILE_DIRECTORY_FILE) {
                Ok(directory) => {
                    return Ok(Self {
                        path,
                        directory,
                        tree,
                        keep: false,
                    })
                }
                Err(e) if e.raw_os_error() == Some(ERROR_ALREADY_EXISTS as i32) => {}
                Err(e) => return Err(e),
            }
        }
    }

    fn rename_to(&mut self, destination: &Path) -> io::Result<()> {
        let name: Vec<u16> = destination.as_os_str().encode_wide().chain([0]).collect();
        let name_offset = std::mem::offset_of!(FILE_RENAME_INFO, FileName);
        let buffer_len = (name_offset + size_of_val(name.as_slice())).max(size_of::<FILE_RENAME_INFO>());
        let mut buffer = vec![0usize; buffer_len.div_ceil(size_of::<usize>())];
        let raw = buffer.as_mut_ptr().cast::<u8>();
        // SAFETY: the aligned buffer holds the header and name. Zero leaves RootDirectory
        // and ReplaceIfExists unset. The destination's canonical parent is held open.
        unsafe {
            (*raw.cast::<FILE_RENAME_INFO>()).FileNameLength = (size_of_val(name.as_slice()) - size_of::<u16>()) as u32;
            std::ptr::copy_nonoverlapping(name.as_ptr().cast::<u8>(), raw.add(name_offset), size_of_val(name.as_slice()));
            if SetFileInformationByHandle(self.directory.as_raw_handle(), FileRenameInfo, raw.cast(), buffer_len as u32) == 0 {
                return Err(io::Error::last_os_error());
            }
        }
        self.path = destination.to_owned();
        Ok(())
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        if !self.keep {
            self.tree.clean(&self.directory);
            dispose(&self.directory);
        }
    }
}

fn install(
    folder: &Path,
    pins: &[DownloadFile],
    fetch: impl FnOnce() -> io::Result<Payload>,
    after_publish: impl FnOnce(&Path) -> io::Result<()>,
) -> io::Result<()> {
    let folder = std::path::absolute(folder)?;
    let chain = lock_directory_chain(&folder)?;
    let program = chain.last().ok_or_else(|| invalid("The ANR program folder could not be opened"))?;
    let program_dir = canonical_path(program)?;
    let destination = program_dir.join(FOLDER);
    fnv_install::guard_write(&folder.join(FOLDER), None).map_err(io::Error::other)?;
    fnv_install::guard_write(&destination, None).map_err(io::Error::other)?;
    let mut tree = Tree::default();
    for pin in pins.iter().filter(|pin| !pin.name.is_empty()) {
        tree.expect(pin.name, *pin);
    }
    match open_relative(program, FOLDER, GENERIC_READ, SHARE_DIRECTORY, FILE_OPEN, FILE_DIRECTORY_FILE) {
        Ok(existing) => return tree.verify(&existing, &destination),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let payload = fetch()?;
    check_directory_path(program, &program_dir)?;
    let mut stage = Stage::create(&program_dir, program, tree)?;
    stage.tree.write(&stage.directory, &payload)?;
    stage.tree.verify(&stage.directory, &stage.path)?;
    // NTFS can refuse to rename with open descendants. The checks release those handles
    // before publishing; re-open them after the rename and recheck bytes and identities.
    check_directory_path(program, &program_dir)?;
    stage.rename_to(&destination)?;
    if let Err(error) = after_publish(&destination).and_then(|()| stage.tree.verify(&stage.directory, &stage.path)) {
        if let Err(rollback) = stage.rename_to(&program_dir.join(staging_name())) {
            // A failed rollback leaves the destination reserved. Cleanup by identity only
            // touches this attempt's entries, even if another writer added children.
            return Err(io::Error::other(format!("{error}; ANR rollback rename failed: {rollback}")));
        }
        return Err(error);
    }
    stage.keep = true;
    Ok(())
}

fn fetch_archive() -> io::Result<Payload> {
    let agent = http_agent();
    let request = |url: &str| {
        agent
            .get(url)
            .config()
            .timeout_recv_body(Some(body_time(ASSET_SIZE)))
            .build()
            .call()
            .map_err(|_| io::Error::other("Could not fetch the ANR release over HTTPS"))
    };
    let mut response = request(ASSET_URL)?;
    if matches!(response.status().as_u16(), 301 | 302 | 303 | 307 | 308) {
        let url = response
            .headers()
            .get("location")
            .and_then(|value| value.to_str().ok())
            .filter(|url| fetch::redirect_allowed(url, false))
            .ok_or_else(|| invalid("Unexpected GitHub ANR release redirect"))?;
        response = request(url)?;
    }
    if response.status() != 200 {
        return Err(io::Error::other(format!("ANR release returned HTTP {}", response.status())));
    }
    if response
        .headers()
        .get("content-encoding")
        .is_some_and(|value| !value.as_bytes().eq_ignore_ascii_case(b"identity"))
    {
        return Err(invalid("Unexpected ANR release content encoding"));
    }
    let mut bytes = Vec::new();
    response.into_body().into_reader().take(ASSET_SIZE + 1).read_to_end(&mut bytes)?;
    verify_archive(&bytes)
}

fn check_executable_redirection(executable: &Path) -> io::Result<()> {
    refuse_redirection(executable)?;
    let file = open_shared_read(executable)?;
    check_kind(&file, false)?;
    refuse_redirection(&canonical_path(&file)?)
}

fn refuse_redirection(executable: &Path) -> io::Result<()> {
    let mut local = executable.as_os_str().to_os_string();
    local.push(".local");
    let entry = OpenOptions::new()
        .access_mode(0)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(local);
    match entry {
        Ok(_) => Err(invalid("Windows DLL redirection (.local) is enabled beside the executable")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// Verified on-disk ANR FG provider tree. Holds the locked ancestor directory chain, the `anr`
/// folder handle, and a read-only handle on `nvngx_dlssg.dll` for as long as the engine uses it.
pub struct Bundle {
    _directories: Vec<File>,
    _dll: File,
    dll_path: PathBuf,
    dll_id: FileIdentity,
    folder_path: PathBuf,
    executable: PathBuf,
}

impl Bundle {
    /// Verifies `<exe_dir>/anr` against every pinned size and SHA-256 hash. Returns `Ok(None)`
    /// when the `anr` folder does not exist.
    pub fn open(executable: &Path) -> io::Result<Option<Self>> {
        Self::open_with_pins(executable, super::pins::FILES, PROVIDER_DLL)
    }

    fn open_with_pins(executable: &Path, pins: &[DownloadFile], dll_name: &'static str) -> io::Result<Option<Self>> {
        let executable = std::path::absolute(executable)?;
        let program_dir = executable.parent().ok_or_else(|| invalid("The executable has no parent folder"))?;
        let mut directories = lock_directory_chain(program_dir)?;
        let program = directories.last().ok_or_else(|| invalid("The ANR program folder could not be opened"))?;
        let program_canonical = canonical_path(program)?;
        let anr_dir = match open_relative(program, FOLDER, GENERIC_READ, SHARE_DIRECTORY, FILE_OPEN, FILE_DIRECTORY_FILE) {
            Ok(dir) => dir,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        };
        check_kind(&anr_dir, true)?;
        check_executable_redirection(&executable)?;
        let folder_path = canonical_path(&anr_dir)?;
        let expected_folder = program_canonical.join(FOLDER);
        check_directory_path(&anr_dir, &expected_folder)?;
        let mut tree = Tree::default();
        for pin in pins.iter().filter(|pin| !pin.name.is_empty()) {
            tree.expect(pin.name, *pin);
        }
        tree.verify(&anr_dir, &expected_folder)?;
        let dll_pin = pins
            .iter()
            .find(|pin| pin.name == dll_name)
            .ok_or_else(|| invalid("ANR manifest is missing the provider DLL"))?;
        let dll_file = open_relative(&anr_dir, dll_name, GENERIC_READ, FILE_SHARE_READ, FILE_OPEN, FILE_NON_DIRECTORY_FILE)?;
        check_kind(&dll_file, false)?;
        let mut hash = fnv_util::sha256::Stream::new();
        let size = io::copy(&mut (&dll_file).take(dll_pin.size + 1), &mut HashWriter(&mut hash))?;
        if size != dll_pin.size || crate::parse_sha256(dll_pin.sha256) != Some(hash.finish()) {
            return Err(invalid(format!("{dll_name} failed ANR size or SHA-256 verification")));
        }
        let dll_path = canonical_path(&dll_file)?;
        let dll_id = file_identity(&dll_file)?;
        directories.push(anr_dir);
        Ok(Some(Self {
            _directories: directories,
            _dll: dll_file,
            dll_path,
            dll_id,
            folder_path,
            executable,
        }))
    }

    pub fn dll_path(&self) -> &Path {
        &self.dll_path
    }

    pub fn folder_path(&self) -> &Path {
        &self.folder_path
    }

    /// Confirms that a loaded module's path refers to the exact file identity pinned by this bundle.
    pub fn matches_dll(&self, path: &Path) -> io::Result<bool> {
        let file = open_shared_read(path)?;
        check_kind(&file, false)?;
        Ok(file_identity(&file)? == self.dll_id && canonical_path(&file)? == self.dll_path)
    }

    /// Refuses Windows `.local` DLL redirection immediately before loading the provider DLL.
    pub fn check_redirection(&self) -> io::Result<()> {
        check_executable_redirection(&self.executable)
    }
}

/// Recursively deletes children inside `parent` using handle-relative `OBJ_DONT_REPARSE` opens.
/// Any reparse point inside the tree is refused rather than followed.
fn remove_tree_contents(parent: &File, path: &Path) -> io::Result<()> {
    check_directory_path(parent, path)?;
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let name = entry.file_name();
        let child_path = path.join(&name);
        let child_meta = fs::symlink_metadata(&child_path)?;
        if child_meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(invalid("ANR folder contains a reparse point; refusing to remove"));
        }
        if child_meta.is_dir() {
            let dir = open_relative_name(
                parent,
                &name,
                GENERIC_READ | DELETE | FILE_READ_ATTRIBUTES,
                SHARE_DIRECTORY,
                FILE_OPEN,
                FILE_DIRECTORY_FILE,
            )?;
            check_kind(&dir, true)?;
            remove_tree_contents(&dir, &child_path)?;
            delete_on_close(&dir)?;
        } else {
            let file = open_relative_name(
                parent,
                &name,
                DELETE | FILE_READ_ATTRIBUTES,
                0,
                FILE_OPEN,
                FILE_NON_DIRECTORY_FILE,
            )?;
            check_kind(&file, false)?;
            delete_on_close(&file)?;
        }
    }
    Ok(())
}

pub(super) fn uninstall(program_dir: &Path) -> io::Result<()> {
    let folder = std::path::absolute(program_dir)?;
    let chain = lock_directory_chain(&folder)?;
    let program = chain.last().ok_or_else(|| invalid("The ANR program folder could not be opened"))?;
    let program_canonical = canonical_path(program)?;
    let destination = program_canonical.join(FOLDER);
    fnv_install::guard_write(&folder.join(FOLDER), None).map_err(io::Error::other)?;
    fnv_install::guard_write(&destination, None).map_err(io::Error::other)?;
    let anr_dir = match open_relative(
        program,
        FOLDER,
        GENERIC_READ | DELETE | FILE_READ_ATTRIBUTES,
        SHARE_DIRECTORY,
        FILE_OPEN,
        FILE_DIRECTORY_FILE,
    ) {
        Ok(dir) => dir,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    check_kind(&anr_dir, true)?;
    remove_tree_contents(&anr_dir, &destination)?;
    delete_on_close(&anr_dir)
}

pub(super) fn download_into(program_dir: &Path) -> io::Result<()> {
    install(program_dir, super::pins::FILES, fetch_archive, |_| Ok(()))
}

pub(super) fn download(_: Acknowledged) -> io::Result<()> {
    let executable = std::env::current_exe()?;
    let folder = executable.parent().ok_or_else(|| invalid("The executable has no parent folder"))?;
    download_into(folder)
}

#[cfg(test)]
mod tests;
