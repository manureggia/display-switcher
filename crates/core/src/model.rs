use serde::{Deserialize, Serialize};

/// Human-readable summary of one active monitor (for UI and listings).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MonitorSummary {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub refresh_hz: f32,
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub display: DisplaySnapshot,
    /// `None` = the profile does not touch audio at all.
    #[serde(default)]
    pub audio: Option<AudioSettings>,
}
