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
pub(crate) fn target_id(path: &DISPLAYCONFIG_PATH_INFO) -> Option<(String, String)> {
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
    set_primary(&primary.id)?;
    // Chosen resolutions/refresh rates, then re-check the layout: a bigger
    // mode can push neighbours into each other.
    if sel.monitors.iter().any(|m| m.mode.is_some()) {
        crate::modes::apply_modes(sel)?;
        set_primary(&primary.id)?;
    }
    // The saved arrangement goes last: it overrides what Windows picked, then
    // the final pass re-checks the primary and any overlap.
    if apply_positions(sel)? {
        set_primary(&primary.id)?;
    }
    Ok(())
}

/// Move every selected monitor to its saved position. Does nothing (returns
/// `false`) unless all of them (but the primary) have one, so a half-specified layout never
/// produces a surprise. Positions are relative to the primary monitor.
fn apply_positions(sel: &DisplaySelection) -> Result<bool> {
    // The primary monitor is the origin, so it needs no saved position.
    if sel.monitors.len() < 2
        || sel
            .monitors
            .iter()
            .any(|m| m.position.is_none() && !m.primary)
    {
        return Ok(false);
    }
    let (mut paths, mut modes) = query(QDC_ONLY_ACTIVE_PATHS)?;
    let mut moved = false;
    for m in &sel.monitors {
        let pos = m.position.unwrap_or(ds_core::Position { x: 0, y: 0 });
        let idx = paths
            .iter()
            .find(|p| target_id(p).map(|(id, _)| id).as_deref() == Some(m.id.as_str()))
            .map(|p| unsafe { p.sourceInfo.Anonymous.modeInfoIdx } as usize);
        let Some(mode) = idx.and_then(|i| modes.get_mut(i)) else {
            continue;
        };
        if mode.infoType != DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE {
            continue;
        }
        unsafe {
            let at = &mut mode.Anonymous.sourceMode.position;
            if at.x != pos.x || at.y != pos.y {
                (at.x, at.y) = (pos.x, pos.y);
                moved = true;
            }
        }
    }
    if !moved {
        return Ok(false);
    }
    let flags =
        SDC_USE_SUPPLIED_DISPLAY_CONFIG | SDC_ALLOW_CHANGES | SDC_APPLY | SDC_SAVE_TO_DATABASE;
    let r = unsafe { SetDisplayConfig(Some(&paths), Some(&modes), flags) };
    paths.clear();
    if r != 0 {
        return Err(Error::Display(format!(
            "could not restore the saved monitor arrangement (code {r})"
        )));
    }
    Ok(true)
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
    let pos = unsafe { m.Anonymous.sourceMode.position };
    for m in modes.iter_mut() {
        if m.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE {
            unsafe {
                m.Anonymous.sourceMode.position.x -= pos.x;
                m.Anonymous.sourceMode.position.y -= pos.y;
            }
        }
    }
    let overlapped = fix_overlaps(&mut modes, idx);
    if pos.x == 0 && pos.y == 0 && !overlapped {
        return Ok(()); // already right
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

/// Changing a resolution can make neighbouring monitors overlap. If any do,
/// lay them out side by side: primary at (0,0), the rest to its right in
/// their previous left-to-right order. Returns whether it changed anything.
fn fix_overlaps(modes: &mut [DISPLAYCONFIG_MODE_INFO], primary_idx: usize) -> bool {
    let rect = |m: &DISPLAYCONFIG_MODE_INFO| unsafe {
        let s = m.Anonymous.sourceMode;
        (s.position.x, s.position.y, s.width as i32, s.height as i32)
    };
    let sources: Vec<usize> = modes
        .iter()
        .enumerate()
        .filter(|(_, m)| m.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE)
        .map(|(i, _)| i)
        .collect();
    let overlap = sources.iter().any(|&a| {
        sources.iter().any(|&b| {
            let (ax, ay, aw, ah) = rect(&modes[a]);
            let (bx, by, bw, bh) = rect(&modes[b]);
            a < b && ax < bx + bw && bx < ax + aw && ay < by + bh && by < ay + ah
        })
    });
    if !overlap {
        return false;
    }
    let mut others: Vec<usize> = sources.into_iter().filter(|&i| i != primary_idx).collect();
    others.sort_by_key(|&i| rect(&modes[i]).0);
    let mut x = rect(&modes[primary_idx]).2;
    {
        modes[primary_idx].Anonymous.sourceMode.position.x = 0;
        modes[primary_idx].Anonymous.sourceMode.position.y = 0;
    }
    for i in others {
        let w = rect(&modes[i]).2;
        {
            modes[i].Anonymous.sourceMode.position.x = x;
            modes[i].Anonymous.sourceMode.position.y = 0;
        }
        x += w;
    }
    true
}
