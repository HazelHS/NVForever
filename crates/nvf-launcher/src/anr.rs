//! The Apex Neural Rendering (ANR FG-V.B20) opt-in card of Settings, Graphics:
//! status display, explicit consent text, and safe install/uninstall folder resolution.
//! Nothing goes online until the player clicks Accept and download.

use nvf_dlss_files::anr::{self, InstallStatus};
use std::path::{Path, PathBuf};

/// Explicit notice shown in the launcher consent modal before any network request starts.
pub const CONSENT_NOTICE: &str = "\
Apex Neural Rendering (ANR FG-V.B20) is a free third-party community beta release from \
apex-compute/ANR. It has no standard open-source license, is not bundled with NVForever, \
and is experimental.\n\n\
Clicking \"Accept and download\" fetches the pinned FG-V.B20 addon archive (~4.0 MiB) \
from GitHub over HTTPS, verifies the archive and all 30 extracted provider files against \
their built-in SHA-256 hashes, discards all bundled installer scripts without running \
them, and installs only the verified provider tree into the `anr` folder beside \
nvforever.exe.\n\n\
You can remove the `anr` folder at any time using the Remove button.";

/// Current on-disk ANR status beside the selected game executable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    pub program_dir: Option<PathBuf>,
    pub install: Option<InstallStatus>,
}

impl Status {
    /// Inspects `<exe_dir>/anr` without touching the network or hashing files.
    pub fn read(game: Option<&Path>) -> Self {
        let program_dir = program_dir_for(game);
        let install = program_dir.as_deref().map(anr::install_status);
        Self { program_dir, install }
    }

    /// True when all 30 pinned provider files are present on disk.
    pub fn complete(&self) -> bool {
        self.install.as_ref().is_some_and(InstallStatus::complete)
    }

    /// True when `<exe_dir>/anr` or any expected file exists on disk (so Remove can be offered).
    pub fn removable(&self) -> bool {
        self.install.as_ref().is_some_and(InstallStatus::any_present)
    }

    /// Human-readable one-line status for the Graphics settings card.
    pub fn summary(&self) -> String {
        match &self.install {
            None => "Choose the NVForever executable in the Game tab first.".to_string(),
            Some(s) if s.complete() => {
                format!("Installed ({} of {} files in {})", s.present, s.total, s.folder.display())
            }
            Some(s) if s.any_present() => {
                format!("Incomplete ({} of {} files in {}): remove and re-download", s.present, s.total, s.folder.display())
            }
            Some(_) => format!("Not installed ({}, ~4.0 MiB optional download)", anr::RELEASE_VERSION),
        }
    }
}

/// The directory beside `game` where `<dir>/anr/` lives, or `None` if no executable is selected.
pub fn program_dir_for(game: Option<&Path>) -> Option<PathBuf> {
    game.and_then(Path::parent).map(Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_reports_unselected_absent_and_partial_installs() {
        let none = Status::read(None);
        assert!(!none.complete());
        assert!(!none.removable());
        assert!(none.summary().contains("Game tab"));

        let root = std::env::temp_dir().join(format!("nvf-launcher-anr-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let exe = root.join("nvforever.exe");

        let empty = Status::read(Some(&exe));
        assert!(!empty.complete());
        assert!(!empty.removable());
        assert!(empty.summary().contains("Not installed"));

        std::fs::create_dir_all(root.join(anr::FOLDER_NAME)).unwrap();
        std::fs::write(root.join(anr::FOLDER_NAME).join(anr::PROVIDER_DLL), b"stub").unwrap();
        let partial = Status::read(Some(&exe));
        assert!(!partial.complete());
        assert!(partial.removable());
        assert!(partial.summary().contains("Incomplete (1 of 30"));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn consent_notice_names_publisher_license_and_experimental_status() {
        assert!(CONSENT_NOTICE.contains("apex-compute/ANR"));
        assert!(CONSENT_NOTICE.contains("no standard open-source license"));
        assert!(CONSENT_NOTICE.contains("not bundled"));
        assert!(CONSENT_NOTICE.contains("experimental"));
        assert!(CONSENT_NOTICE.contains("SHA-256"));
    }
}
