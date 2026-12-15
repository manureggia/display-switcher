//! Build a display layout from a list of chosen monitors (no capture needed).
//!
//! Strategy (see docs/microsoft/SetDisplayConfig*.html): take one path per
//! chosen target from QDC_ALL_PATHS, mark it active and set both mode indices
//! to INVALID; with SDC_USE_SUPPLIED_DISPLAY_CONFIG Windows then picks the
//! best source/target modes. A second call moves the desktop so the primary
//! monitor sits at (0,0).

use std::collections::HashSet;
use std::mem::size_of;

use ds_core::{AvailableMonitor, DisplaySelection, Error, Result};
use windows::Win32::Devices::Display::*;

use crate::display::{adapter_path, query, wstr};

const PATH_ACTIVE: u32 = 0x1;
const MODE_IDX_INVALID: u32 = 0xFFFF_FFFF;

/// Stable id: adapter device path + monitor device path.
fn target_id(path: &DISPLAYCONFIG_PATH_INFO) -> Option<(String, String)> {
    let mut p = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
    p.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
    p.header.size = size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
    p.header.adapterId = path.targetInfo.adapterId;
    p.header.id = path.targetInfo.id;
    if unsafe { DisplayConfigGetDeviceInfo(&mut p.header) } != 0 {
        return None;
    }
    let adapter = adapter_path(path.targetInfo.adapterId)?;
    let device = wstr(&p.monitorDevicePath);
    // Some outputs have no monitor path (nothing attached): fall back to the
    // target index so the entry is still unique.
    let device = if device.is_empty() {
        format!("target{}", path.targetInfo.id)
    } else {
        device
    };
    let friendly = wstr(&p.monitorFriendlyDeviceName);
    let name = if friendly.is_empty() {
        format!("Display {}", path.targetInfo.id)
    } else {
        friendly
    };
    Some((format!("{adapter}|{device}"), name))
}

pub fn available_monitors() -> Result<Vec<AvailableMonitor>> {
    let (all, _) = query(QDC_ALL_PATHS)?;
    let (active_paths, _) = query(QDC_ONLY_ACTIVE_PATHS)?;
    let active: HashSet<String> = active_paths
        .iter()
        .filter_map(|p| target_id(p).map(|(id, _)| id))
        .collect();
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for p in &all {
        if !p.targetInfo.targetAvailable.as_bool() {
            continue;
        }
        if let Some((id, name)) = target_id(p) {
            if seen.insert(id.clone()) {
                out.push(AvailableMonitor {
                    active: active.contains(&id),
                    id,
                    name,
                });
            }
        }
    }
    Ok(out)
}

pub fn apply_selection(sel: &DisplaySelection) -> Result<()> {
    if sel.monitors.is_empty() {
        return Err(Error::Display("select at least one monitor".into()));
    }
    let (all, _) = query(QDC_ALL_PATHS)?;
    let candidates: Vec<(String, DISPLAYCONFIG_PATH_INFO)> = all
        .into_iter()
        .filter(|p| p.targetInfo.targetAvailable.as_bool())
        .filter_map(|p| target_id(&p).map(|(id, _)| (id, p)))
        .collect();

    let mut chosen: Vec<DISPLAYCONFIG_PATH_INFO> = Vec::new();
    let mut used_sources: HashSet<(u32, i32, u32)> = HashSet::new();
    for m in &sel.monitors {
        let found = candidates.iter().find(|(id, p)| {
            id == &m.id && {
                let s = p.sourceInfo;
                !used_sources.contains(&(s.adapterId.LowPart, s.adapterId.HighPart, s.id))
            }
        });
        let Some((_, p)) = found else {
            return Err(Error::Display(format!(
                "monitor '{}' is not connected or powered on",
                m.name
            )));
        };
        let s = p.sourceInfo;
        used_sources.insert((s.adapterId.LowPart, s.adapterId.HighPart, s.id));
        let mut p = *p;
        p.flags = PATH_ACTIVE;
        p.sourceInfo.Anonymous.modeInfoIdx = MODE_IDX_INVALID;
        p.targetInfo.Anonymous.modeInfoIdx = MODE_IDX_INVALID;
        chosen.push(p);
    }

    let base = SDC_USE_SUPPLIED_DISPLAY_CONFIG | SDC_ALLOW_CHANGES;
    let r = unsafe { SetDisplayConfig(Some(&chosen), None, base | SDC_VALIDATE) };
    if r != 0 {
        return Err(Error::Display(format!(
            "Windows rejected this monitor combination (code {r})"
        )));
    }
    let r =
        unsafe { SetDisplayConfig(Some(&chosen), None, base | SDC_APPLY | SDC_SAVE_TO_DATABASE) };
    if r != 0 {
        return Err(Error::Display(format!(
            "SetDisplayConfig failed (code {r})"
        )));
    }

    let primary = sel
        .monitors
        .iter()
        .find(|m| m.primary)
        .unwrap_or(&sel.monitors[0]);
    set_primary(&primary.id)
}

/// Shift every source so that the monitor `primary_id` ends up at (0,0).
fn set_primary(primary_id: &str) -> Result<()> {
    let (mut paths, mut modes) = query(QDC_ONLY_ACTIVE_PATHS)?;
    let Some(idx) = paths
        .iter()
        .find(|p| target_id(p).map(|(id, _)| id).as_deref() == Some(primary_id))
        .map(|p| unsafe { p.sourceInfo.Anonymous.modeInfoIdx } as usize)
    else {
        return Ok(()); // nothing to do; layout already applied
    };
    let Some(m) = modes.get(idx) else {
        return Ok(());
    };
    if m.infoType != DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE {
        return Ok(());
    }
    let pos = unsafe { m.Anonymous.sourceMode.position };
    if pos.x == 0 && pos.y == 0 {
        return Ok(());
    }
    for m in modes.iter_mut() {
        if m.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE {
            unsafe {
                m.Anonymous.sourceMode.position.x -= pos.x;
                m.Anonymous.sourceMode.position.y -= pos.y;
            }
        }
    }
    let flags =
        SDC_USE_SUPPLIED_DISPLAY_CONFIG | SDC_ALLOW_CHANGES | SDC_APPLY | SDC_SAVE_TO_DATABASE;
    let r = unsafe { SetDisplayConfig(Some(&paths), Some(&modes), flags) };
    paths.clear();
    if r != 0 {
        return Err(Error::Display(format!(
            "could not set the primary monitor (code {r})"
        )));
    }
    Ok(())
}
