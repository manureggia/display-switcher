//! Display backend built on the Windows CCD API
//! (QueryDisplayConfig / SetDisplayConfig).

use std::collections::HashMap;
use std::mem::size_of;

use ds_core::{DisplayBackend, DisplaySnapshot, Error, MonitorSummary, Result};
use serde::{Deserialize, Serialize};
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::{ERROR_SUCCESS, LUID, WIN32_ERROR};

const PLATFORM: &str = "windows-ccd";
/// DISPLAYCONFIG_PATH_ACTIVE (wingdi.h)
const DISPLAYCONFIG_PATH_ACTIVE: u32 = 0x1;

/// Raw CCD arrays (as hex of the POD structs) plus what is needed to remap
/// adapter LUIDs, which change across reboots.
#[derive(Serialize, Deserialize)]
struct Saved {
    paths: String,
    modes: String,
    /// (luid low, luid high, adapter device path)
    adapters: Vec<(u32, i32, String)>,
}

pub struct WindowsDisplay;

fn werr(what: &str, code: i32) -> Error {
    Error::Display(format!("{what} failed (code {code})"))
}

fn check(what: &str, r: WIN32_ERROR) -> Result<()> {
    if r == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(werr(what, r.0 as i32))
    }
}

fn to_hex<T: Copy>(items: &[T]) -> String {
    let bytes = unsafe {
        std::slice::from_raw_parts(items.as_ptr() as *const u8, std::mem::size_of_val(items))
    };
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn from_hex<T: Copy>(s: &str) -> Result<Vec<T>> {
    let sz = size_of::<T>();
    if !s.len().is_multiple_of(2) || !(s.len() / 2).is_multiple_of(sz) {
        return Err(Error::Display("corrupt saved display data".into()));
    }
    let bytes: Vec<u8> = (0..s.len() / 2)
        .map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16))
        .collect::<std::result::Result<_, _>>()
        .map_err(|_| Error::Display("corrupt saved display data".into()))?;
    Ok(bytes
        .chunks_exact(sz)
        .map(|c| unsafe { std::ptr::read_unaligned(c.as_ptr() as *const T) })
        .collect())
}

pub(crate) fn query(
    flags: QUERY_DISPLAY_CONFIG_FLAGS,
) -> Result<(Vec<DISPLAYCONFIG_PATH_INFO>, Vec<DISPLAYCONFIG_MODE_INFO>)> {
    // The configuration can change between the two calls: retry on
    // ERROR_INSUFFICIENT_BUFFER (122).
    for _ in 0..5 {
        let (mut np, mut nm) = (0u32, 0u32);
        check("GetDisplayConfigBufferSizes", unsafe {
            GetDisplayConfigBufferSizes(flags, &mut np, &mut nm)
        })?;
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize];
        let r = unsafe {
            QueryDisplayConfig(
                flags,
                &mut np,
                paths.as_mut_ptr(),
                &mut nm,
                modes.as_mut_ptr(),
                None,
            )
        };
        if r.0 == 122 {
            continue;
        }
        check("QueryDisplayConfig", r)?;
        paths.truncate(np as usize);
        modes.truncate(nm as usize);
        return Ok((paths, modes));
    }
    Err(Error::Display(
        "display configuration keeps changing".into(),
    ))
}

pub(crate) fn wstr(buf: &[u16]) -> String {
    let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..n])
}

pub(crate) fn adapter_path(luid: LUID) -> Option<String> {
    let mut p = DISPLAYCONFIG_ADAPTER_NAME::default();
    p.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_ADAPTER_NAME;
    p.header.size = size_of::<DISPLAYCONFIG_ADAPTER_NAME>() as u32;
    p.header.adapterId = luid;
    if unsafe { DisplayConfigGetDeviceInfo(&mut p.header) } != 0 {
        return None;
    }
    Some(wstr(&p.adapterDevicePath))
}

fn target_name(path: &DISPLAYCONFIG_PATH_INFO) -> String {
    let mut p = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
    p.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
    p.header.size = size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
    p.header.adapterId = path.targetInfo.adapterId;
    p.header.id = path.targetInfo.id;
    if unsafe { DisplayConfigGetDeviceInfo(&mut p.header) } == 0 {
        let n = wstr(&p.monitorFriendlyDeviceName);
        if !n.is_empty() {
            return n;
        }
    }
    format!("Display {}", path.targetInfo.id)
}

fn luid_key(l: LUID) -> (u32, i32) {
    (l.LowPart, l.HighPart)
}

fn summarize(
    paths: &[DISPLAYCONFIG_PATH_INFO],
    modes: &[DISPLAYCONFIG_MODE_INFO],
) -> Vec<MonitorSummary> {
    let mut out = Vec::new();
    for p in paths {
        if p.flags & DISPLAYCONFIG_PATH_ACTIVE == 0 {
            continue;
        }
        // Without virtual-mode awareness the source mode index is in `Anonymous`.
        let idx = unsafe { p.sourceInfo.Anonymous.modeInfoIdx } as usize;
        let (mut w, mut h, mut x, mut y) = (0, 0, 0, 0);
        if let Some(m) = modes.get(idx) {
            if m.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE {
                let s = unsafe { m.Anonymous.sourceMode };
                (w, h, x, y) = (s.width, s.height, s.position.x, s.position.y);
            }
        }
        let rr = p.targetInfo.refreshRate;
        let hz = if rr.Denominator != 0 {
            rr.Numerator as f32 / rr.Denominator as f32
        } else {
            0.0
        };
        out.push(MonitorSummary {
            name: target_name(p),
            id: crate::selection::target_id(p)
                .map(|(id, _)| id)
                .unwrap_or_default(),
            width: w,
            height: h,
            refresh_hz: (hz * 100.0).round() / 100.0,
            x,
            y,
            primary: x == 0 && y == 0,
        });
    }
    out
}

/// Map saved adapter LUIDs to the LUIDs currently in use (matched by
/// adapter device path), rewriting paths and modes in place.
fn remap_luids(
    saved: &Saved,
    paths: &mut [DISPLAYCONFIG_PATH_INFO],
    modes: &mut [DISPLAYCONFIG_MODE_INFO],
) -> Result<()> {
    let (all, _) = query(QDC_ALL_PATHS)?;
    let mut current: HashMap<String, LUID> = HashMap::new();
    for p in &all {
        for l in [p.sourceInfo.adapterId, p.targetInfo.adapterId] {
            if let Some(path) = adapter_path(l) {
                current.insert(path, l);
            }
        }
    }
    let mut map: HashMap<(u32, i32), LUID> = HashMap::new();
    for (lo, hi, path) in &saved.adapters {
        let new = current.get(path).ok_or_else(|| {
            Error::Display("a graphics adapter used by this profile is not present".into())
        })?;
        map.insert((*lo, *hi), *new);
    }
    let fix = |l: &mut LUID| -> Result<()> {
        *l = *map.get(&luid_key(*l)).ok_or_else(|| {
            Error::Display("saved display data references unknown adapter".into())
        })?;
        Ok(())
    };
    for p in paths.iter_mut() {
        fix(&mut p.sourceInfo.adapterId)?;
        fix(&mut p.targetInfo.adapterId)?;
    }
    for m in modes.iter_mut() {
        fix(&mut m.adapterId)?;
    }
    Ok(())
}

impl DisplayBackend for WindowsDisplay {
    fn available_monitors(&self) -> Result<Vec<ds_core::AvailableMonitor>> {
        crate::selection::available_monitors()
    }

    fn monitor_modes(&self) -> Result<Vec<ds_core::MonitorModes>> {
        crate::modes::monitor_modes()
    }

    fn apply_selection(&self, sel: &ds_core::DisplaySelection) -> Result<()> {
        crate::selection::apply_selection(sel)
    }

    fn monitors(&self) -> Result<Vec<MonitorSummary>> {
        let (paths, modes) = query(QDC_ONLY_ACTIVE_PATHS)?;
        Ok(summarize(&paths, &modes))
    }

    fn capture(&self) -> Result<DisplaySnapshot> {
        let (paths, modes) = query(QDC_ONLY_ACTIVE_PATHS)?;
        let mut seen = HashMap::new();
        for p in &paths {
            for l in [p.sourceInfo.adapterId, p.targetInfo.adapterId] {
                if let Some(path) = adapter_path(l) {
                    seen.insert(luid_key(l), path);
                }
            }
        }
        let saved = Saved {
            paths: to_hex(&paths),
            modes: to_hex(&modes),
            adapters: seen.into_iter().map(|((lo, hi), p)| (lo, hi, p)).collect(),
        };
        Ok(DisplaySnapshot {
            platform: PLATFORM.into(),
            monitors: summarize(&paths, &modes),
            data: serde_json::to_value(saved).map_err(|e| Error::Display(e.to_string()))?,
        })
    }

    fn apply(&self, snapshot: &DisplaySnapshot) -> Result<()> {
        if snapshot.platform != PLATFORM {
            return Err(Error::Display(format!(
                "profile was made for '{}'",
                snapshot.platform
            )));
        }
        let saved: Saved = serde_json::from_value(snapshot.data.clone())
            .map_err(|e| Error::Display(e.to_string()))?;
        let mut paths: Vec<DISPLAYCONFIG_PATH_INFO> = from_hex(&saved.paths)?;
        let mut modes: Vec<DISPLAYCONFIG_MODE_INFO> = from_hex(&saved.modes)?;
        remap_luids(&saved, &mut paths, &mut modes)?;

        let base = SDC_USE_SUPPLIED_DISPLAY_CONFIG | SDC_ALLOW_CHANGES;
        let r = unsafe { SetDisplayConfig(Some(&paths), Some(&modes), base | SDC_VALIDATE) };
        if r != 0 {
            return Err(Error::Display(format!(
                "this layout is not valid right now (code {r}); is every monitor connected and powered on?"
            )));
        }
        let r = unsafe {
            SetDisplayConfig(
                Some(&paths),
                Some(&modes),
                base | SDC_APPLY | SDC_SAVE_TO_DATABASE,
            )
        };
        if r != 0 {
            return Err(werr("SetDisplayConfig", r));
        }
        Ok(())
    }
}
