//! Windows toast notifications.
//!
//! An unpackaged exe has no identity, so toasts would be attributed to
//! PowerShell. We register our own AppUserModelID under HKCU (no admin
//! needed) with a display name and icon.

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

use tauri_winrt_notification::Toast;

pub const APP_ID: &str = "dev.displayswitcher.app";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const ICON_PNG: &[u8] = include_bytes!("../icons/icon.png");

fn icon_path() -> PathBuf {
    ds_core::default_store_path().with_file_name("icon.png")
}

/// Idempotent; call once at startup.
pub fn register() {
    let icon = icon_path();
    if let Some(dir) = icon.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(&icon, ICON_PNG);
    let key = format!("HKCU\\Software\\Classes\\AppUserModelId\\{APP_ID}");
    for (name, value) in [
        ("DisplayName", "Display Switcher".to_string()),
        ("IconUri", icon.display().to_string()),
    ] {
        let _ = Command::new("reg")
            .args(["add", &key, "/v", name, "/t", "REG_SZ", "/d", &value, "/f"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }
}

/// Fire-and-forget toast with a title and up to two lines of text.
pub fn show(title: &str, line1: &str, line2: &str) {
    let (title, line1, line2) = (title.to_string(), line1.to_string(), line2.to_string());
    std::thread::spawn(move || {
        let mut t = Toast::new(APP_ID).title(&title);
        if !line1.is_empty() {
            t = t.text1(&line1);
        }
        if !line2.is_empty() {
            t = t.text2(&line2);
        }
        let _ = t.show();
    });
}
