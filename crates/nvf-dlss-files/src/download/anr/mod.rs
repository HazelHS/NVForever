//! The pinned Apex Compute FG V.B20 addon. The Windows installer uses only the
//! provider tree and never executes the release's scripts.
use std::io;
use std::path::{Path, PathBuf};

use super::DownloadFile;
#[cfg(any(windows, test))]
use super::{decode, zip};
mod pins;
#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub use windows::Bundle;

/// Subfolder under the executable's directory holding the verified ANR FG provider tree.
pub const FOLDER_NAME: &str = "anr";
/// Provider DLL inside [`FOLDER_NAME`].
pub const PROVIDER_DLL: &str = "nvngx_dlssg.dll";
/// Pinned SHA-256 of the FG-V.B20 `nvngx_dlssg.dll` provider binary.
pub const PROVIDER_SHA256: &str = "138abe36a55003847dcf2b18c5e208138fb8e542b263cfeeb36613f362cee6f6";
/// Pinned upstream release tag.
pub const RELEASE_VERSION: &str = "FG-V.B20";
/// Public upstream release page shown in the opt-in consent dialog.
pub const RELEASE_URL: &str = "https://github.com/apex-compute/ANR/releases/tag/FG-V.B20";
/// Number of provider files installed into [`FOLDER_NAME`].
pub const INSTALLED_FILE_COUNT: usize = 30;

// Official Apex Compute FG V.B20 addon. See docs/spec-notes/anr-frame-generation.md.
#[cfg(windows)]
const ASSET_URL: &str = "https://github.com/apex-compute/ANR/releases/download/FG-V.B20/anr-fg-V.B20-addon.zip";
#[cfg(any(windows, test))]
const ASSET_SIZE: u64 = 4_130_422;
#[cfg(any(windows, test))]
const ASSET_SHA256: &str = "750885d982b0e58e815004da698999f3b85f20c84a28c33cc15ae54e555f70ae";

/// Lightweight on-disk presence summary for `<program_dir>/anr` (no network access, no hashing).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallStatus {
    pub folder: PathBuf,
    pub present: usize,
    pub total: usize,
    pub dll_present: bool,
    pub folder_exists: bool,
}

impl InstallStatus {
    /// Every pinned provider file exists at its expected relative path.
    pub fn complete(&self) -> bool {
        self.total > 0 && self.present == self.total && self.dll_present
    }

    /// The `anr` folder or at least one expected file exists on disk.
    pub fn any_present(&self) -> bool {
        self.folder_exists || self.present > 0
    }
}

/// Checks whether the pinned ANR provider files exist under `program_dir/anr`.
pub fn install_status(program_dir: &Path) -> InstallStatus {
    let folder = program_dir.join(FOLDER_NAME);
    let folder_exists = folder.exists();
    let mut present = 0usize;
    let mut total = 0usize;
    for pin in pins::FILES.iter().filter(|pin| !pin.name.is_empty()) {
        total += 1;
        if folder.join(pin.name).is_file() {
            present += 1;
        }
    }
    let dll_present = folder.join(PROVIDER_DLL).is_file();
    InstallStatus { folder, present, total, dll_present, folder_exists }
}

/// Acknowledgment for one download, issued by the affirmative button in the Frame generation settings or launcher.
pub struct Acknowledged(());

impl Acknowledged {
    pub fn by_player() -> Self {
        Self(())
    }
}

/// Installs the pinned Windows provider under the current executable's directory, on the caller's worker thread.
pub fn install(acknowledged: Acknowledged, network_allowed: bool) -> io::Result<()> {
    if !network_allowed {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "ANR download disabled by --no-default-network",
        ));
    }
    #[cfg(windows)]
    return windows::download(acknowledged);
    #[cfg(not(windows))]
    {
        let _ = acknowledged;
        Err(io::Error::new(io::ErrorKind::Unsupported, "ANR download is available on Windows only"))
    }
}

/// Installs the pinned Windows provider under `program_dir/anr`, on the caller's worker thread.
pub fn install_into(acknowledged: Acknowledged, network_allowed: bool, program_dir: &Path) -> io::Result<()> {
    let _ = acknowledged;
    if !network_allowed {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "ANR download disabled by --no-default-network",
        ));
    }
    #[cfg(windows)]
    return windows::download_into(program_dir);
    #[cfg(not(windows))]
    {
        let _ = program_dir;
        Err(io::Error::new(io::ErrorKind::Unsupported, "ANR download is available on Windows only"))
    }
}

/// Removes an installed `program_dir/anr` folder without following reparse points or junctions.
/// Returns `Ok(())` if the folder is already absent.
pub fn uninstall(program_dir: &Path) -> io::Result<()> {
    #[cfg(windows)]
    return windows::uninstall(program_dir);
    #[cfg(not(windows))]
    {
        let _ = program_dir;
        Err(io::Error::new(io::ErrorKind::Unsupported, "ANR uninstall is available on Windows only"))
    }
}

#[cfg(any(windows, test))]
fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

#[cfg(any(windows, test))]
type Payload = Vec<(&'static str, Vec<u8>)>;

#[cfg(any(windows, test))]
fn verify_archive(bytes: &[u8]) -> io::Result<Payload> {
    if bytes.len() as u64 != ASSET_SIZE || crate::parse_sha256(ASSET_SHA256) != Some(fnv_util::sha256::digest(bytes)) {
        return Err(invalid("ANR archive failed size or SHA-256 verification"));
    }
    extract(bytes, pins::FILES)
}

#[cfg(any(windows, test))]
fn extract(bytes: &[u8], files: &[DownloadFile]) -> io::Result<Payload> {
    let zip::End::Directory(directory) = zip::find_end(bytes, 0).map_err(invalid)? else {
        return Err(invalid("Unexpected ZIP64 ANR archive"));
    };
    let start = directory.offset as usize;
    let end = start + directory.size as usize;
    let entries = zip::read_directory(&bytes[start..end], &directory).map_err(invalid)?;
    if entries.len() != files.len() {
        return Err(invalid("Unexpected ANR archive entry count"));
    }
    for entry in &entries {
        // APPNOTE external attributes. Regular POSIX files (including mode-only entries)
        // are permitted. Refuse Unix links/special files and DOS directories/reparse points.
        let kind = (entry.external_attributes >> 16) & 0o170000;
        if !matches!(kind, 0 | 0o100000)
            || entry.external_attributes & 0x410 != 0
            || entry.name != entry.archive_name
            || !files.iter().any(|file| file.zip_path == entry.name)
        {
            return Err(invalid("Unexpected ANR archive entry type or path"));
        }
    }
    let selected = zip::select(&entries, files).map_err(|error| invalid(error.to_string()))?;
    let spans = zip::plan(&selected, &entries, &directory).map_err(invalid)?;
    let mut payload = Vec::new();
    for span in spans {
        for (index, end) in span.items {
            let item = &selected[index];
            let local = &bytes[item.entry.local_offset as usize..end as usize];
            let field = |start, end| local.get(start..end).ok_or_else(|| invalid("Truncated ANR local entry"));
            let header = zip::local_header(field(0, zip::LOCAL_HEADER_LEN)?.try_into().unwrap()).map_err(invalid)?;
            let name_end = zip::LOCAL_HEADER_LEN + header.name_len;
            if field(zip::LOCAL_HEADER_LEN, name_end)? != item.file.zip_path.as_bytes()
                || header.method != item.entry.method
                || header.flags != item.entry.flags
            {
                return Err(invalid("ANR local and central entries differ"));
            }
            let start = name_end + header.extra_len;
            let packed = field(start, start + item.entry.compressed as usize)?;
            let mut unpacked = Vec::new();
            let decoded = decode::decode(packed, header.method, item.file.size, &mut unpacked, &|| false)
                .map_err(|error| invalid(format!("ANR entry decompression failed: {error:?}")))?;
            decode::verify(&decoded, item.entry.crc32, &item.file).map_err(|error| invalid(error.to_string()))?;
            if !item.file.name.is_empty() {
                payload.push((item.file.name, unpacked));
            }
        }
    }
    Ok(payload)
}

#[cfg(test)]
mod tests {
    use super::super::test_zip::{build, Options, TestEntry};
    use super::*;

    const FILE: DownloadFile = DownloadFile {
        name: "nested/payload",
        zip_path: "upstream/nested/payload",
        size: 5,
        sha256: "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824",
    };

    #[test]
    fn anr_offline_policy_refuses_even_an_acknowledged_request() {
        let error = install(Acknowledged::by_player(), false).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        let dir = std::env::temp_dir();
        let error_into = install_into(Acknowledged::by_player(), false, &dir).unwrap_err();
        assert_eq!(error_into.kind(), io::ErrorKind::PermissionDenied);
    }

    #[test]
    fn anr_installed_file_count_matches_pins() {
        let count = pins::FILES.iter().filter(|file| !file.name.is_empty()).count();
        assert_eq!(count, INSTALLED_FILE_COUNT);
        let dll = pins::FILES.iter().find(|file| file.name == PROVIDER_DLL).expect("provider DLL pin");
        assert_eq!(dll.sha256, PROVIDER_SHA256);
    }

    #[test]
    fn anr_install_status_reports_empty_and_partial_folders() {
        let root = std::env::temp_dir().join(format!("nvf-anr-status-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let empty = install_status(&root);
        assert!(!empty.folder_exists);
        assert!(!empty.any_present());
        assert!(!empty.complete());
        assert_eq!(empty.present, 0);
        assert_eq!(empty.total, INSTALLED_FILE_COUNT);

        std::fs::create_dir_all(root.join(FOLDER_NAME)).unwrap();
        std::fs::write(root.join(FOLDER_NAME).join(PROVIDER_DLL), b"stub").unwrap();
        let partial = install_status(&root);
        assert!(partial.folder_exists);
        assert!(partial.any_present());
        assert!(partial.dll_present);
        assert_eq!(partial.present, 1);
        assert!(!partial.complete());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn anr_zip_refuses_unknown_paths_links_and_wrong_size() {
        let archive = |path, bytes| build(&[TestEntry::deflated(path, bytes)], &Options::default());
        let good = archive(FILE.zip_path, b"hello");
        assert_eq!(extract(&good, &[FILE]).unwrap(), [(FILE.name, b"hello".to_vec())]);
        for path in ["../payload", "/absolute", "upstream\\nested\\payload", "upstream/nested/unexpected"] {
            assert!(extract(&archive(path, b"hello"), &[FILE]).is_err(), "{path}");
        }
        assert!(extract(&archive(FILE.zip_path, b"hello!"), &[FILE]).is_err());
        let mut link = good;
        let zip::End::Directory(directory) = zip::find_end(&link, 0).unwrap() else {
            panic!()
        };
        let offset = directory.offset as usize + 38;
        link[offset..offset + 4].copy_from_slice(&(0o120777u32 << 16).to_le_bytes());
        assert!(extract(&link, &[FILE]).is_err());
        assert!(verify_archive(&link).is_err());
    }

    #[test]
    #[ignore = "requires the upstream archive already downloaded over HTTPS"]
    fn anr_live_release_matches_every_pin() {
        let archive = std::fs::read(std::env::var_os("NVF_TEST_ANR_ARCHIVE").unwrap()).unwrap();
        assert_eq!(verify_archive(&archive).unwrap().len(), 30);
    }
}
