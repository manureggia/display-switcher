//! Windows backends (CCD display API, MMDevice audio).
#![cfg(windows)]

pub mod audio;
pub mod display;
pub mod modes;
pub mod selection;

pub use audio::WindowsAudio;
pub use display::WindowsDisplay;

/// Two-letter primary language of the Windows display language ("it", "en",
/// ...), used to pick the language of the app's own texts.
pub fn ui_language() -> &'static str {
    use windows::Win32::Globalization::GetUserDefaultUILanguage;
    // The low 10 bits of a LANGID are the primary language.
    match unsafe { GetUserDefaultUILanguage() } & 0x3ff {
        0x10 => "it",
        _ => "en",
    }
}
