//! Whether this copy of the app is allowed to replace itself.

use serde::Serialize;

/// How this installation can take an update.
///
/// `Install` means Tauri's updater may download the signed bundle, replace the
/// current install and relaunch. `Download` means only a link to the release
/// page is safe: the files are owned by a package manager (deb/rpm/AUR), and
/// writing over them would leave the system's package database lying about
/// what is installed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateSupport {
    Install,
    Download,
}

#[tauri::command]
pub fn update_support() -> UpdateSupport {
    #[cfg(target_os = "linux")]
    {
        // The updater replaces the AppImage file itself. Deb/rpm/AUR installs
        // are upgraded by their package manager instead.
        if std::env::var_os("APPIMAGE").is_some() {
            return UpdateSupport::Install;
        }
        UpdateSupport::Download
    }
    #[cfg(not(target_os = "linux"))]
    {
        UpdateSupport::Install
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_linux_build_outside_an_appimage_never_replaces_itself() {
        // The test process is not an AppImage, so this is the package-manager
        // case; the assertion is platform-specific on purpose.
        if cfg!(target_os = "linux") && std::env::var_os("APPIMAGE").is_none() {
            assert_eq!(update_support(), UpdateSupport::Download);
        }
    }
}
