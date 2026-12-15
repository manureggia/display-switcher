use crate::error::Result;
use crate::model::{
    AudioDevice, AudioKind, AvailableMonitor, DisplaySelection, DisplaySnapshot, MonitorModes,
    MonitorSummary,
};

pub trait DisplayBackend {
    /// Currently active monitors.
    fn monitors(&self) -> Result<Vec<MonitorSummary>>;
    /// Supported modes of the monitors that are active right now (modes of
    /// inactive monitors cannot be enumerated).
    fn monitor_modes(&self) -> Result<Vec<MonitorModes>>;
    /// Every connected monitor, active or not.
    fn available_monitors(&self) -> Result<Vec<AvailableMonitor>>;
    /// Turn on exactly the selected monitors (primary at 0,0), others off.
    fn apply_selection(&self, selection: &DisplaySelection) -> Result<()>;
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
