use crate::error::Result;
use crate::model::{AudioDevice, AudioKind, DisplaySnapshot, MonitorSummary};

pub trait DisplayBackend {
    /// Currently active monitors.
    fn monitors(&self) -> Result<Vec<MonitorSummary>>;
    /// Capture the current layout.
    fn capture(&self) -> Result<DisplaySnapshot>;
    /// Apply a previously captured layout.
    fn apply(&self, snapshot: &DisplaySnapshot) -> Result<()>;
}

pub trait AudioBackend {
    /// Active audio endpoints of the given kind.
    fn devices(&self, kind: AudioKind) -> Result<Vec<AudioDevice>>;
    /// Make `id` the default endpoint (all roles). Fails if absent/inactive.
    fn set_default(&self, kind: AudioKind, id: &str) -> Result<()>;
}
