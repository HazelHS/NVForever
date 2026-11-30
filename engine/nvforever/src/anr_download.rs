//! The Frame generation row's ANR download action. It leaves the active setting alone.

use bevy::prelude::*;
use fnv_util::words::tr;

pub(crate) const CHOICE: &str = "Download Apex Neural Rendering…";

#[derive(Resource)]
pub(crate) struct Policy {
    pub network_allowed: bool,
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
    tr(CHOICE).to_string()
}

pub(crate) fn ask(world: &mut World) -> bool {
    if !offered(world) {
        return false;
    }
    #[cfg(windows)]
    return windows::ask(world);
    #[cfg(not(windows))]
    false
}

#[cfg(windows)]
mod windows {
    use super::*;
    use bevy::window::{PrimaryWindow, RawHandleWrapper};
    use nvf_dlss_files::anr;
    use std::sync::{Arc, Mutex};
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, IDYES, MB_DEFBUTTON2, MB_ICONQUESTION, MB_YESNO};

    #[derive(Clone, Copy)]
    enum Status {
        Running,
        Installed,
        Failed,
    }

    #[derive(Resource)]
    pub(super) struct Task(Arc<Mutex<Status>>);

    impl Task {
        fn status(&self) -> Status {
            *self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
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

    pub(super) fn ask(world: &mut World) -> bool {
        if world.get_resource::<Task>().is_some_and(|task| !matches!(task.status(), Status::Failed)) {
            return false;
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
        let message = wide(tr("Download the FG V.B20 beta binaries and model files from Apex Compute's GitHub release? Apex Compute has published no open-source license for these files. This download only installs the files. NVForever cannot use them for frame generation yet."));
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
        world.insert_resource(Task(status));
        true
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
        world.insert_resource(Policy { network_allowed: true });
        assert_eq!(offered(&world), cfg!(windows));
        assert!(!ask(&mut world), "consent requires a primary window");
    }
}
