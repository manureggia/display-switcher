//! Windows backends (CCD display API, MMDevice audio).
#![cfg(windows)]

pub mod audio;
pub mod display;
pub mod modes;
pub mod selection;

pub use audio::WindowsAudio;
pub use display::WindowsDisplay;
