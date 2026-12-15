//! Resolution / refresh-rate enumeration and selection through the classic
//! GDI API (EnumDisplaySettings / ChangeDisplaySettingsEx), which is far
//! simpler and more robust than hand-building CCD target timings.

use std::mem::size_of;

use ds_core::{DisplayMode, DisplaySelection, Error, MonitorModes, Result};
use windows::core::PCWSTR;
use windows::Win32::Devices::Display::*;
use windows::Win32::Graphics::Gdi::*;

use crate::display::{query, wstr};
use crate::selection::target_id;

pub(crate) struct ActiveMonitor {
    pub id: String,
    pub name: String,
    /// GDI device name, e.g. `\\.\DISPLAY1`, as a NUL-terminated wide string.
    pub gdi: Vec<u16>,
}

pub(crate) fn active_monitors() -> Result<Vec<ActiveMonitor>> {
    let (paths, _) = query(QDC_ONLY_ACTIVE_PATHS)?;
    let mut out = Vec::new();
    for p in &paths {
        let Some((id, name)) = target_id(p) else {
            continue;
        };
        let mut s = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
        s.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
        s.header.size = size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
        s.header.adapterId = p.sourceInfo.adapterId;
        s.header.id = p.sourceInfo.id;
        if unsafe { DisplayConfigGetDeviceInfo(&mut s.header) } != 0 {
            continue;
        }
        let mut gdi: Vec<u16> = wstr(&s.viewGdiDeviceName).encode_utf16().collect();
        gdi.push(0);
        out.push(ActiveMonitor { id, name, gdi });
    }
    Ok(out)
}

fn blank() -> DEVMODEW {
    DEVMODEW {
        dmSize: size_of::<DEVMODEW>() as u16,
        ..Default::default()
    }
}

fn enum_settings(gdi: &[u16], index: ENUM_DISPLAY_SETTINGS_MODE) -> Option<DEVMODEW> {
    let mut dm = blank();
    unsafe { EnumDisplaySettingsW(PCWSTR(gdi.as_ptr()), index, &mut dm) }
        .as_bool()
        .then_some(dm)
}

fn to_mode(dm: &DEVMODEW) -> DisplayMode {
    DisplayMode {
        width: dm.dmPelsWidth,
        height: dm.dmPelsHeight,
        refresh_hz: dm.dmDisplayFrequency,
    }
}

pub fn monitor_modes() -> Result<Vec<MonitorModes>> {
    let mut out = Vec::new();
    for m in active_monitors()? {
        let current = enum_settings(&m.gdi, ENUM_CURRENT_SETTINGS).map(|d| to_mode(&d));
        let mut modes = Vec::new();
        let mut i = 0;
        while let Some(dm) = enum_settings(&m.gdi, ENUM_DISPLAY_SETTINGS_MODE(i)) {
            i += 1;
            // 1 Hz / 0 Hz entries mean "hardware default"; skip them.
            if dm.dmBitsPerPel >= 32 && dm.dmDisplayFrequency > 1 {
                let mode = to_mode(&dm);
                if !modes.contains(&mode) {
                    modes.push(mode);
                }
            }
        }
        modes.sort_by_key(|m| std::cmp::Reverse((m.width * m.height, m.refresh_hz)));
        out.push(MonitorModes {
            id: m.id,
            name: m.name,
            current,
            modes,
        });
    }
    Ok(out)
}

/// Apply the chosen resolution / refresh rate of every selected monitor that
/// has one. Monitors without a mode are left as Windows chose them.
pub fn apply_modes(sel: &DisplaySelection) -> Result<()> {
    let wanted: Vec<_> = sel.monitors.iter().filter(|m| m.mode.is_some()).collect();
    if wanted.is_empty() {
        return Ok(());
    }
    let active = active_monitors()?;
    let mut first_error = None;
    for m in wanted {
        let mode = m.mode.expect("filtered above");
        let Some(a) = active.iter().find(|a| a.id == m.id) else {
            first_error.get_or_insert(Error::Display(format!(
                "monitor '{}' is not active, cannot set its resolution",
                m.name
            )));
            continue;
        };
        let Some(mut dm) = enum_settings(&a.gdi, ENUM_CURRENT_SETTINGS) else {
            first_error.get_or_insert(Error::Display(format!(
                "could not read the current mode of '{}'",
                m.name
            )));
            continue;
        };
        dm.dmPelsWidth = mode.width;
        dm.dmPelsHeight = mode.height;
        dm.dmDisplayFrequency = mode.refresh_hz;
        // dmPosition keeps its current value and is already in dmFields.
        dm.dmFields |= DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY | DM_POSITION;
        let r = unsafe {
            ChangeDisplaySettingsExW(
                PCWSTR(a.gdi.as_ptr()),
                Some(&dm),
                None,
                CDS_UPDATEREGISTRY | CDS_NORESET,
                None,
            )
        };
        if r != DISP_CHANGE_SUCCESSFUL {
            first_error.get_or_insert(Error::Display(format!(
                "{}x{} @{}Hz was not accepted for '{}' (code {})",
                mode.width, mode.height, mode.refresh_hz, m.name, r.0
            )));
        }
    }
    // Commit everything queued with CDS_NORESET in one go.
    let r = unsafe { ChangeDisplaySettingsExW(PCWSTR::null(), None, None, CDS_TYPE(0), None) };
    if r != DISP_CHANGE_SUCCESSFUL && first_error.is_none() {
        first_error = Some(Error::Display(format!(
            "applying the resolution failed (code {})",
            r.0
        )));
    }
    first_error.map_or(Ok(()), Err)
}
