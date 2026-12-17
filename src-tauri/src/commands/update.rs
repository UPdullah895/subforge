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


/// Accent colour advertised by a running Hyprland session (Omarchy themes set
/// `general:col.active_border`). Returns `#rrggbb` or None outside Hyprland.
#[tauri::command]
pub fn system_theme_accent() -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        let output = std::process::Command::new("hyprctl")
            .args(["getoption", "general:col.active_border", "-j"])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let value: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;
        let gradient = value.get("gradient")?.as_str()?;
        let token = gradient.split_whitespace().next()?;
        let hex = token.strip_prefix("rgba(").and_then(|s| s.strip_suffix(')')).unwrap_or(token);
        let hex = hex.trim_start_matches('#');
        if hex.len() >= 8 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
            let rgb = &hex[2..8];
            return Some(format!("#{rgb}"));
        }
        if hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(format!("#{hex}"));
        }
    }
    None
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
