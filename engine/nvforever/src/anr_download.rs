//! The Frame generation row's ANR download action and opt-in consent flow.
//! Downloads the pinned FG-V.B20 provider tree into `<exe_dir>/anr/` only after explicit
//! user acknowledgment, and optionally activates `FrameGenKind::Anr` once verified.

use bevy::prelude::*;
use fnv_util::words::tr;
use std::sync::atomic::{AtomicBool, Ordering};

pub(crate) const CHOICE: &str = "Download Apex Neural Rendering…";

#[derive(Resource)]
pub(crate) struct Policy {
    pub network_allowed: bool,
}

/// Cached flag set once the pinned ANR files are verified on disk this session.
static INSTALLED_CACHE: AtomicBool = AtomicBool::new(false);

#[cfg(test)]
thread_local! {
    static TEST_INSTALLED_OVERRIDE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

#[cfg(test)]
pub(crate) struct TestInstalledOverride(Option<bool>);

#[cfg(test)]
impl TestInstalledOverride {
    pub(crate) fn new(value: Option<bool>) -> Self {
        let previous = TEST_INSTALLED_OVERRIDE.with(|cell| cell.replace(value));
        Self(previous)
    }
}

#[cfg(test)]
impl Drop for TestInstalledOverride {
    fn drop(&mut self) {
        TEST_INSTALLED_OVERRIDE.with(|cell| cell.set(self.0));
    }
}

/// Returns true when all 30 pinned ANR FG-V.B20 files are present in `<exe_dir>/anr/`.
pub(crate) fn installed_on_disk() -> bool {
    #[cfg(test)]
    if let Some(override_val) = TEST_INSTALLED_OVERRIDE.with(std::cell::Cell::get) {
        return override_val;
    }
    if INSTALLED_CACHE.load(Ordering::Relaxed) {
        return true;
    }
    let present = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(nvf_dlss_files::anr::install_status))
        .is_some_and(|status| status.complete());
    if present {
        INSTALLED_CACHE.store(true, Ordering::Relaxed);
    }
    present
}

pub(crate) fn is_choice(name: &str) -> bool {
    name == CHOICE
}

pub(crate) fn offered(world: &World) -> bool {
    cfg!(windows) && world.get_resource::<Policy>().is_some_and(|policy| policy.network_allowed)
}

pub(crate) fn label(world: &World) -> String {
    #[cfg(windows)]
    if let Some(task) = world.get_resource::<windows::Task>() {
        return task.label();
    }
    let _ = world;
    if installed_on_disk() {
        return tr("Apex Neural Rendering files installed").to_string();
    }
    tr(CHOICE).to_string()
}

/// Prompt for consent and download ANR FG-V.B20 without changing the active Frame generation mode.
pub(crate) fn ask(world: &mut World) -> bool {
    ask_inner(world, false)
}

/// Prompt for consent and download ANR FG-V.B20, switching `FrameGeneration` to `Anr` once
/// verification succeeds. Returns `false` if offline, canceled, or no primary window is present,
/// leaving the previous Frame generation choice untouched.
pub(crate) fn ask_and_select(world: &mut World) -> bool {
    ask_inner(world, true)
}

fn ask_inner(world: &mut World, select_on_success: bool) -> bool {
    if !offered(world) {
        return false;
    }
    #[cfg(windows)]
    return windows::ask(world, select_on_success);
    #[cfg(not(windows))]
    {
        let _ = select_on_success;
        false
    }
}

/// Polls an active background ANR download and activates `FrameGenKind::Anr` if the download was
/// triggered by selecting `ANR (Experimental)`.
pub(crate) fn poll_download(world: &mut World) {
    #[cfg(windows)]
    windows::poll(world);
    #[cfg(not(windows))]
    let _ = world;
}

#[cfg(windows)]
mod windows {
    use super::*;
    use bevy::window::{PrimaryWindow, RawHandleWrapper};
    use nvf_dlss_files::anr;
    use std::sync::{Arc, Mutex};
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, IDYES, MB_DEFBUTTON2, MB_ICONQUESTION, MB_YESNO};

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(super) enum Status {
        Running,
        Installed,
        Failed,
    }

    #[derive(Resource)]
    pub(super) struct Task {
        pub(super) state: Arc<Mutex<Status>>,
        pub(super) select_on_success: bool,
        pub(super) applied: bool,
    }

    impl Task {
        pub(super) fn status(&self) -> Status {
            *self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
        }

        pub(super) fn label(&self) -> String {
            match self.status() {
                Status::Running => tr("Downloading Apex Neural Rendering…"),
                Status::Installed => tr("Apex Neural Rendering files installed"),
                Status::Failed => tr("Apex Neural Rendering download failed. Retry…"),
            }
            .to_string()
        }
    }

    pub(super) fn ask(world: &mut World, select_on_success: bool) -> bool {
        if let Some(mut task) = world.get_resource_mut::<Task>() {
            match task.status() {
                Status::Running => {
                    if select_on_success {
                        task.select_on_success = true;
                    }
                    return false;
                }
                Status::Installed => return false,
                Status::Failed => {}
            }
        }
        let Ok(window) = world.query_filtered::<&RawHandleWrapper, With<PrimaryWindow>>().single(world) else {
            return false;
        };
        let wgpu::rwh::RawWindowHandle::Win32(window) = window.get_window_handle() else {
            return false;
        };
        let hwnd = window.hwnd.get() as windows_sys::Win32::Foundation::HWND;
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let title = wide(tr("Download Apex Neural Rendering?"));
        let message = wide(tr("Download the FG V.B20 beta binaries and model files (~4 MB) from Apex Compute's GitHub release (apex-compute/ANR)? Apex Compute has published no open-source license for these files, and they are not bundled with NVForever. Every file is verified by SHA-256 before enabling experimental ANR frame generation."));
        // SAFETY: the primary window is live on this thread. Both strings are NUL-terminated.
        let button = unsafe { MessageBoxW(hwnd, message.as_ptr(), title.as_ptr(), MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION) };
        if button != IDYES {
            return false;
        }
        let network_allowed = offered(world);
        let status = Arc::new(Mutex::new(Status::Running));
        let worker_status = status.clone();
        let started = std::thread::Builder::new().name("nvf-anr-download".into()).spawn(move || {
            let result = anr::install(anr::Acknowledged::by_player(), network_allowed);
            let status = match result {
                Ok(()) => {
                    INSTALLED_CACHE.store(true, Ordering::Relaxed);
                    info!("ANR download: verified and installed FG V.B20");
                    Status::Installed
                }
                Err(error) => {
                    warn!("ANR download: {error}");
                    Status::Failed
                }
            };
            *worker_status.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = status;
        });
        if let Err(error) = started {
            warn!("ANR download: could not start worker: {error}");
            *status.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Status::Failed;
        }
        world.insert_resource(Task { state: status, select_on_success, applied: false });
        true
    }

    pub(super) fn poll(world: &mut World) {
        let activate = {
            let Some(mut task) = world.get_resource_mut::<Task>() else { return };
            if task.applied {
                return;
            }
            match task.status() {
                Status::Installed => {
                    INSTALLED_CACHE.store(true, Ordering::Relaxed);
                    task.applied = true;
                    task.select_on_success
                }
                Status::Failed => {
                    task.applied = true;
                    false
                }
                Status::Running => false,
            }
        };
        if activate {
            if let Some(mut fg) = world.get_resource_mut::<crate::frame_gen::FrameGeneration>() {
                fg.kind = crate::frame_gen::FrameGenKind::Anr;
                info!("ANR download: activated ANR (Experimental) frame generation after verification");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn anr_action_fails_closed_without_network_permission() {
        let mut world = World::new();
        assert!(!offered(&world));
        let args = crate::Args::try_parse_from(["nvforever", "--no-default-network"]).unwrap();
        world.insert_resource(Policy {
            network_allowed: !args.no_default_network,
        });
        assert!(!offered(&world));
        assert!(!ask(&mut world));
        assert!(!ask_and_select(&mut world));
        world.insert_resource(Policy { network_allowed: true });
        assert_eq!(offered(&world), cfg!(windows));
        assert!(!ask(&mut world), "consent requires a primary window");
        assert!(!ask_and_select(&mut world), "selection download also requires a primary window");
    }

    #[cfg(windows)]
    #[test]
    fn anr_poll_activates_frame_generation_only_on_verified_install() {
        use std::sync::{Arc, Mutex};

        let mut world = World::new();
        world.insert_resource(crate::frame_gen::FrameGeneration { kind: crate::frame_gen::FrameGenKind::Off });
        let state = Arc::new(Mutex::new(windows::Status::Running));
        world.insert_resource(windows::Task { state: state.clone(), select_on_success: true, applied: false });

        // Running: keeps previous choice.
        poll_download(&mut world);
        assert_eq!(world.resource::<crate::frame_gen::FrameGeneration>().kind, crate::frame_gen::FrameGenKind::Off);

        // Failed: keeps previous choice and marks handled.
        *state.lock().unwrap() = windows::Status::Failed;
        poll_download(&mut world);
        assert_eq!(world.resource::<crate::frame_gen::FrameGeneration>().kind, crate::frame_gen::FrameGenKind::Off);

        // Fresh retry that succeeds with select_on_success=true switches to Anr.
        let ok_state = Arc::new(Mutex::new(windows::Status::Installed));
        world.insert_resource(windows::Task { state: ok_state, select_on_success: true, applied: false });
        poll_download(&mut world);
        assert_eq!(world.resource::<crate::frame_gen::FrameGeneration>().kind, crate::frame_gen::FrameGenKind::Anr);
    }
}
