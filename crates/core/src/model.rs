use serde::{Deserialize, Serialize};

/// Human-readable summary of one active monitor (for UI and listings).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MonitorSummary {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub refresh_hz: f32,
    /// Stable monitor id (same as `AvailableMonitor::id`); empty in old snapshots.
    #[serde(default)]
    pub id: String,
    pub x: i32,
    pub y: i32,
    pub primary: bool,
}

/// Opaque, platform-specific display layout plus a readable summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DisplaySnapshot {
    /// Which backend produced `data` (e.g. "windows-ccd").
    pub platform: String,
    pub monitors: Vec<MonitorSummary>,
    pub data: serde_json::Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AudioKind {
    Playback,
    Recording,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioDeviceRef {
    /// Stable endpoint id (Windows: IMMDevice id).
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioDevice {
    pub id: String,
    pub name: String,
    pub kind: AudioKind,
    pub is_default: bool,
}

/// Optional audio part of a profile. `None` fields are left untouched.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioSettings {
    pub playback: Option<AudioDeviceRef>,
    pub recording: Option<AudioDeviceRef>,
}

/// A monitor that is physically connected (it may currently be inactive).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AvailableMonitor {
    /// Stable id (Windows: adapter path + monitor device path).
    pub id: String,
    pub name: String,
    /// Currently part of the desktop.
    pub active: bool,
}

/// A resolution + refresh rate (whole Hz, as Windows lists them).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DisplayMode {
    pub width: u32,
    pub height: u32,
    pub refresh_hz: u32,
}

/// Modes a monitor supports, as last seen while it was active.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonitorModes {
    pub id: String,
    pub name: String,
    pub current: Option<DisplayMode>,
    pub modes: Vec<DisplayMode>,
}

/// Top-left corner of a monitor on the virtual desktop. The primary monitor
/// is at (0,0); the others are relative to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Position {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectedMonitor {
    pub id: String,
    pub name: String,
    /// Exactly one selected monitor should be primary (at 0,0).
    #[serde(default)]
    pub primary: bool,
    /// `None` = let Windows pick the mode.
    #[serde(default)]
    pub mode: Option<DisplayMode>,
    /// Where the monitor sits on the desktop. `None` = let Windows arrange it.
    /// Only used when every selected monitor has one.
    #[serde(default)]
    pub position: Option<Position>,
}

/// "Only these monitors are on" — built in the app, no capture needed.
/// Resolution and refresh rate are picked by Windows from its own database.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisplaySelection {
    pub monitors: Vec<SelectedMonitor>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    /// Exact captured layout. Used when `selection` is absent.
    #[serde(default)]
    pub display: Option<DisplaySnapshot>,
    /// Monitors chosen in the editor; takes precedence over `display`.
    #[serde(default)]
    pub selection: Option<DisplaySelection>,
    /// `None` = the profile does not touch audio at all.
    #[serde(default)]
    pub audio: Option<AudioSettings>,
    /// Global shortcut, e.g. "Ctrl+Alt+1".
    #[serde(default)]
    pub hotkey: Option<String>,
}

impl Profile {
    /// Names of the monitors this profile turns on (for listings).
    pub fn monitor_names(&self) -> Vec<String> {
        if let Some(sel) = &self.selection {
            sel.monitors.iter().map(|m| m.name.clone()).collect()
        } else if let Some(d) = &self.display {
            d.monitors.iter().map(|m| m.name.clone()).collect()
        } else {
            Vec::new()
        }
    }
}
