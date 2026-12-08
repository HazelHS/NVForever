use super::*;
use std::cell::RefCell;
use std::os::windows::io::RawHandle;

#[derive(Debug, PartialEq, Eq)]
struct NativeOpen {
    parent: RawHandle,
    handle: RawHandle,
    disposition: u32,
    information: usize,
}

thread_local! {
    static OPENS: RefCell<Option<Vec<NativeOpen>>> = const { RefCell::new(None) };
}

pub(super) fn record_native_open(parent: RawHandle, handle: RawHandle, disposition: u32, information: usize) {
    OPENS.with_borrow_mut(|opens| {
        if let Some(opens) = opens {
            opens.push(NativeOpen {
                parent,
                handle,
                disposition,
                information,
            });
        }
    });
}

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        loop {
            let path = std::env::temp_dir().join(staging_name());
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => panic!("{error}"),
            }
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const PIN: DownloadFile = DownloadFile {
    name: "programs/test/pack.nrx",
    zip_path: "",
    size: 5,
    sha256: "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824",
};

fn sample() -> io::Result<Payload> {
    Ok(vec![(PIN.name, b"hello".to_vec())])
}

#[test]
fn anr_stage_is_created_and_locked_by_the_same_native_call() {
    let scratch = Scratch::new();
    let program = open_directory(&scratch.0, GENERIC_READ).unwrap();
    OPENS.with_borrow_mut(|opens| *opens = Some(Vec::new()));
    let stage = Stage::create(&scratch.0, &program, Tree::default()).unwrap();
    let opens = OPENS.with_borrow_mut(|opens| opens.take().unwrap());
    // IO_STATUS_BLOCK.Information = FILE_CREATED (2). An open after a separate mkdir
    // either never visits the hook or records FILE_OPEN/FILE_OPENED instead.
    assert_eq!(
        opens,
        [NativeOpen {
            parent: program.as_raw_handle(),
            handle: stage.directory.as_raw_handle(),
            disposition: FILE_CREATE,
            information: 2
        }]
    );
    assert!(fs::rename(&stage.path, scratch.0.join("replacement")).is_err());
}

#[test]
fn anr_nested_install_verifies_and_never_repairs_in_place() {
    let scratch = Scratch::new();
    let path = scratch.0.join(FOLDER).join(PIN.name);
    install(&scratch.0, &[PIN], sample, |_| Ok(())).unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"hello");
    install(&scratch.0, &[PIN], || panic!("already installed"), |_| Ok(())).unwrap();
    fs::write(&path, b"other").unwrap();
    assert!(install(&scratch.0, &[PIN], || panic!("must preserve existing"), |_| Ok(())).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"other");
}

#[test]
fn anr_failed_post_publish_check_rolls_back_own_directory() {
    let scratch = Scratch::new();
    let error = install(&scratch.0, &[PIN], sample, |_| Err(invalid("post-publish failure"))).unwrap_err();
    assert_eq!(error.to_string(), "post-publish failure");
    assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 0);
}

#[test]
fn anr_rollback_failure_preserves_replacement_and_retry_leaves_it_alone() {
    let scratch = Scratch::new();
    let blocker = std::cell::OnceCell::new();
    let published = scratch.0.join(FOLDER).join(PIN.name);
    let error = install(&scratch.0, &[PIN], sample, |destination| {
        let needle = destination.join(PIN.name);
        fs::remove_file(&needle)?;
        fs::write(&needle, b"competing file")?;
        blocker.set(crate::open_shared_read(&needle)?).unwrap();
        Err(invalid("post-publish failure"))
    })
    .unwrap_err()
    .to_string();
    assert!(error.contains("post-publish failure"), "{error}");
    assert!(error.contains("rollback rename failed"), "{error}");
    let id = file_identity(blocker.get().unwrap()).unwrap();
    drop(blocker);
    assert!(install(&scratch.0, &[PIN], || panic!("must preserve existing"), |_| Ok(())).is_err());
    assert_eq!(file_identity(&crate::open_shared_read(&published).unwrap()).unwrap(), id);
    assert_eq!(fs::read(&published).unwrap(), b"competing file");
}

#[test]
fn anr_non_overwriting_publication_preserves_an_install_that_wins_the_race() {
    let scratch = Scratch::new();
    let destination = scratch.0.join(FOLDER);
    let error = install(
        &scratch.0,
        &[PIN],
        || {
            fs::create_dir(&destination)?;
            fs::write(destination.join("owner"), b"competitor")?;
            sample()
        },
        |_| panic!("must not publish"),
    )
    .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::AlreadyExists, "{error}");
    assert_eq!(fs::read(destination.join("owner")).unwrap(), b"competitor");
    assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 1);
}

#[test]
#[ignore = "makes an HTTPS request to the pinned GitHub release"]
fn anr_https_fetch_publishes_the_expected_tree() {
    let scratch = Scratch::new();
    install(&scratch.0, crate::anr::pins::FILES, fetch_archive, |_| Ok(())).unwrap();
    install(
        &scratch.0,
        crate::anr::pins::FILES,
        || panic!("the matching tree should skip the network"),
        |_| Ok(()),
    )
    .unwrap();
}

#[test]
fn anr_rejects_a_junction_in_the_parent_chain() {
    let scratch = Scratch::new();
    let real = scratch.0.join("real");
    let junction = scratch.0.join("junction");
    fs::create_dir(&real).unwrap();
    assert!(std::process::Command::new("cmd.exe")
        .args(["/d", "/c", "mklink", "/J"])
        .arg(&junction)
        .arg(&real)
        .output()
        .unwrap()
        .status
        .success());
    let result = install(&junction, &[PIN], || panic!("must reject before fetching"), |_| Ok(()));
    assert!(result.is_err());
    fs::remove_dir(&junction).unwrap();
    assert_eq!(fs::read_dir(real).unwrap().count(), 0);
}

#[test]
fn anr_refuses_even_a_pinned_file_if_it_is_hard_linked() {
    let scratch = Scratch::new();
    let existing = scratch.0.join(FOLDER).join(PIN.name);
    let outside = scratch.0.join("outside");
    fs::create_dir_all(existing.parent().unwrap()).unwrap();
    fs::write(&outside, b"hello").unwrap();
    fs::hard_link(&outside, &existing).unwrap();
    let error = install(&scratch.0, &[PIN], || panic!("must refuse linked installation"), |_| Ok(())).unwrap_err();
    assert!(error.to_string().contains("hard-linked"), "{error}");
    assert_eq!(fs::read(&outside).unwrap(), b"hello");
}

const DLL_PIN: DownloadFile = DownloadFile {
    name: PROVIDER_DLL,
    zip_path: "",
    size: 5,
    sha256: "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824",
};

fn sample_bundle_payload() -> io::Result<Payload> {
    Ok(vec![(DLL_PIN.name, b"hello".to_vec()), (PIN.name, b"hello".to_vec())])
}

#[test]
fn anr_bundle_open_verifies_pins_and_refuses_tampering_and_dot_local() {
    let scratch = Scratch::new();
    let exe = scratch.0.join("nvforever.exe");
    fs::write(&exe, b"exe").unwrap();
    // Absent anr folder returns Ok(None).
    assert!(Bundle::open_with_pins(&exe, &[DLL_PIN, PIN], PROVIDER_DLL).unwrap().is_none());

    // Valid installed tree opens, pins the DLL handle, and matches its canonical path.
    install(&scratch.0, &[DLL_PIN, PIN], sample_bundle_payload, |_| Ok(())).unwrap();
    let bundle = Bundle::open_with_pins(&exe, &[DLL_PIN, PIN], PROVIDER_DLL).unwrap().expect("bundle");
    assert!(bundle.matches_dll(bundle.dll_path()).unwrap());
    assert!(bundle.matches_dll(&scratch.0.join(FOLDER).join(PROVIDER_DLL)).unwrap());
    assert!(bundle.check_redirection().is_ok());

    // While the bundle is open, the DLL cannot be overwritten (shared read only).
    assert!(fs::write(scratch.0.join(FOLDER).join(PROVIDER_DLL), b"tampr").is_err());

    // Adding an <exe>.local marker fails check_redirection and Bundle::open.
    let dot_local = scratch.0.join("nvforever.exe.local");
    fs::write(&dot_local, b"").unwrap();
    assert!(bundle.check_redirection().is_err());
    drop(bundle);
    let err = Bundle::open_with_pins(&exe, &[DLL_PIN, PIN], PROVIDER_DLL).err().unwrap();
    assert!(err.to_string().contains("redirection"), "{err}");
    fs::remove_file(&dot_local).unwrap();

    // Runtime nr_fg-*.log files written by ANR at the root of anr/ are permitted across restarts.
    let runtime_log = scratch.0.join(FOLDER).join("nr_fg-20261207-185212.log");
    fs::write(&runtime_log, b"[info] ok\n").unwrap();
    let reopened = Bundle::open_with_pins(&exe, &[DLL_PIN, PIN], PROVIDER_DLL).unwrap().expect("bundle with runtime log");
    drop(reopened);

    // Hard-linked nr_fg-*.log files are refused so log writes cannot target files outside anr/.
    let outside_log = scratch.0.join("outside.log");
    fs::write(&outside_log, b"keep").unwrap();
    let hardlinked_log = scratch.0.join(FOLDER).join("nr_fg-hardlink.log");
    fs::hard_link(&outside_log, &hardlinked_log).unwrap();
    let err = Bundle::open_with_pins(&exe, &[DLL_PIN, PIN], PROVIDER_DLL).err().unwrap();
    assert!(err.to_string().contains("hard-linked"), "{err}");
    fs::remove_file(&hardlinked_log).unwrap();
    fs::remove_file(&outside_log).unwrap();

    // A directory named nr_fg-*.log is refused.
    let dir_log = scratch.0.join(FOLDER).join("nr_fg-dir.log");
    fs::create_dir(&dir_log).unwrap();
    assert!(Bundle::open_with_pins(&exe, &[DLL_PIN, PIN], PROVIDER_DLL).is_err());
    fs::remove_dir(&dir_log).unwrap();

    // A DLL disguised with the nr_fg- prefix is still rejected.
    let disguised = scratch.0.join(FOLDER).join("nr_fg-evil.dll");
    fs::write(&disguised, b"bad").unwrap();
    assert!(Bundle::open_with_pins(&exe, &[DLL_PIN, PIN], PROVIDER_DLL).is_err());
    fs::remove_file(&disguised).unwrap();

    // Unexpected file in anr/ is rejected.
    let rogue = scratch.0.join(FOLDER).join("rogue.dll");
    fs::write(&rogue, b"bad").unwrap();
    assert!(Bundle::open_with_pins(&exe, &[DLL_PIN, PIN], PROVIDER_DLL).is_err());
    fs::remove_file(&rogue).unwrap();

    // Tampered file bytes are rejected.
    fs::write(scratch.0.join(FOLDER).join(PIN.name), b"world").unwrap();
    assert!(Bundle::open_with_pins(&exe, &[DLL_PIN, PIN], PROVIDER_DLL).is_err());
}

#[test]
fn anr_uninstall_removes_installed_tree_and_refuses_junctions() {
    let scratch = Scratch::new();
    // Absent folder is a no-op.
    uninstall(&scratch.0).unwrap();

    // Install, create a runtime nr_fg-*.log, and uninstall cleanly.
    install(&scratch.0, &[DLL_PIN, PIN], sample_bundle_payload, |_| Ok(())).unwrap();
    fs::write(scratch.0.join(FOLDER).join("nr_fg-20261207-191157.log"), b"[info] ok\n").unwrap();
    assert!(scratch.0.join(FOLDER).join(PROVIDER_DLL).is_file());
    uninstall(&scratch.0).unwrap();
    assert!(!scratch.0.join(FOLDER).exists());

    // Junction at <program_dir>/anr is refused without touching target contents.
    let target = scratch.0.join("outside-target");
    fs::create_dir(&target).unwrap();
    fs::write(target.join("keep.txt"), b"safe").unwrap();
    let anr_junction = scratch.0.join(FOLDER);
    assert!(std::process::Command::new("cmd.exe")
        .args(["/d", "/c", "mklink", "/J"])
        .arg(&anr_junction)
        .arg(&target)
        .output()
        .unwrap()
        .status
        .success());
    let err = uninstall(&scratch.0).unwrap_err();
    assert!(err.to_string().contains("reparse"), "{err}");
    assert_eq!(fs::read(target.join("keep.txt")).unwrap(), b"safe");
    fs::remove_dir(&anr_junction).unwrap();
}
