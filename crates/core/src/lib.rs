//! Platform-independent core: profiles, storage and backend traits.

pub mod backend;
pub mod error;
pub mod model;
pub mod service;
pub mod store;

pub use backend::{AudioBackend, DisplayBackend};
pub use error::{Error, Result};
pub use model::{
    AudioDevice, AudioDeviceRef, AudioKind, AudioSettings, AvailableMonitor, DisplayMode,
    DisplaySelection, DisplaySnapshot, MonitorModes, MonitorSummary, Position, Profile,
    SelectedMonitor,
};
pub use service::{ApplyReport, PendingAudio, Service};
pub use store::{default_store_path, ProfileStore};
