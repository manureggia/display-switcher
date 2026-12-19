use std::thread::sleep;
use std::time::Duration;

use crate::backend::{AudioBackend, DisplayBackend};
use crate::error::{Error, Result};
use crate::model::{AudioDevice, AudioDeviceRef, AudioKind, AudioSettings, Profile};
use crate::store::ProfileStore;

/// Outcome of applying a profile. Display failure aborts; audio problems are
/// reported here because the display layout has already been changed.
#[derive(Debug, Default)]
pub struct ApplyReport {
    /// Real failures (the device exists but could not be selected, ...).
    pub audio_errors: Vec<String>,
    /// Devices that were not (yet) visible to Windows. Not an error: call
    /// [`Service::wait_for_audio`] to switch as soon as they show up.
    pub pending: Vec<PendingAudio>,
}

/// An audio device a profile wants but Windows does not list yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingAudio {
    pub kind: AudioKind,
    pub device: AudioDeviceRef,
}

/// Strip a leading "N - " port index from an audio endpoint name.
fn normalize_audio_name(name: &str) -> String {
    let t = name.trim();
    let rest = t.trim_start_matches(|c: char| c.is_ascii_digit());
    let stripped = if rest.len() < t.len() {
        rest.strip_prefix(" - ")
    } else {
        None
    };
    stripped.unwrap_or(t).trim().to_lowercase()
}

/// Orchestrates display and audio backends.
pub struct Service<D, A> {
    pub display: D,
    pub audio: A,
    /// How many times to retry selecting an audio device. Right after a
    /// display switch the HDMI/DP audio endpoint of the new monitor may take
    /// a few seconds to appear.
    pub audio_retries: u32,
    pub audio_retry_delay: Duration,
}

impl<D: DisplayBackend, A: AudioBackend> Service<D, A> {
    pub fn new(display: D, audio: A) -> Self {
        Self {
            display,
            audio,
            audio_retries: 20,
            audio_retry_delay: Duration::from_millis(500),
        }
    }

    /// Capture the current layout; with `with_audio` also the current default
    /// playback and recording devices.
    pub fn capture(&self, name: &str, with_audio: bool) -> Result<Profile> {
        if name.trim().is_empty() {
            return Err(Error::EmptyName);
        }
        let audio = if with_audio {
            Some(self.current_audio()?)
        } else {
            None
        };
        Ok(Profile {
            name: name.to_string(),
            display: Some(self.display.capture()?),
            selection: None,
            audio,
            hotkey: None,
        })
    }

    fn current_audio(&self) -> Result<AudioSettings> {
        let default_of = |kind| -> Result<Option<AudioDeviceRef>> {
            Ok(self
                .audio
                .devices(kind)?
                .into_iter()
                .find(|d| d.is_default)
                .map(|d| AudioDeviceRef {
                    id: d.id,
                    name: d.name,
                }))
        };
        Ok(AudioSettings {
            playback: default_of(AudioKind::Playback)?,
            recording: default_of(AudioKind::Recording)?,
        })
    }

    pub fn apply(&self, profile: &Profile) -> Result<ApplyReport> {
        // Selection (built in the editor) wins over a captured layout; a
        // profile with neither is audio-only and leaves the displays alone.
        if let Some(sel) = &profile.selection {
            self.display.apply_selection(sel)?;
        } else if let Some(snap) = &profile.display {
            self.display.apply(snap)?;
        }
        let mut report = ApplyReport::default();
        if let Some(audio) = &profile.audio {
            for (kind, dev) in [
                (AudioKind::Playback, &audio.playback),
                (AudioKind::Recording, &audio.recording),
            ] {
                if let Some(dev) = dev {
                    match self.set_audio_with_retry(kind, dev) {
                        Ok(()) => {}
                        Err(Error::AudioDeviceMissing(_)) => report.pending.push(PendingAudio {
                            kind,
                            device: dev.clone(),
                        }),
                        Err(e) => report.audio_errors.push(e.to_string()),
                    }
                }
            }
        }
        Ok(report)
    }

    /// Keep polling until every pending device can be made the default, the
    /// `timeout` elapses, or `cancelled()` returns true (e.g. a newer profile
    /// was applied). `on_set` is called for each device as it gets switched.
    /// Returns the devices that were still missing at the end.
    pub fn wait_for_audio(
        &self,
        mut pending: Vec<PendingAudio>,
        timeout: Duration,
        poll: Duration,
        cancelled: &dyn Fn() -> bool,
        on_set: &mut dyn FnMut(&PendingAudio),
    ) -> Vec<PendingAudio> {
        let start = std::time::Instant::now();
        loop {
            pending.retain(|p| {
                let done = match self.resolve_audio(p.kind, &p.device) {
                    Ok(Some(d)) => self.audio.set_default(p.kind, &d.id).is_ok(),
                    _ => false,
                };
                if done {
                    on_set(p);
                }
                !done
            });
            if pending.is_empty() || cancelled() || start.elapsed() >= timeout {
                return pending;
            }
            sleep(poll);
        }
    }

    /// Find the live endpoint for a saved device. Windows can change an
    /// endpoint id (driver update/reinstall, device re-created) and HDMI/DP
    /// names carry a port index prefix ("3 - Monitor (AMD ...)") that changes
    /// when cables move, so fall back to the name without that prefix.
    fn resolve_audio(&self, kind: AudioKind, dev: &AudioDeviceRef) -> Result<Option<AudioDevice>> {
        let mut list = self.audio.devices(kind)?;
        if let Some(i) = list.iter().position(|d| d.id == dev.id) {
            return Ok(Some(list.swap_remove(i)));
        }
        let want = normalize_audio_name(&dev.name);
        let mut hits: Vec<_> = list
            .into_iter()
            .filter(|d| normalize_audio_name(&d.name) == want)
            .collect();
        Ok(if hits.len() == 1 { hits.pop() } else { None })
    }

    /// Re-read the profile from `store` and, if a saved audio device was found
    /// under a different id or name, save the current ones. This way a later
    /// change of the other property is still recognised. Returns whether the
    /// profile was updated. Devices that are not listed are left untouched.
    pub fn refresh_audio_refs(&self, store: &ProfileStore, name: &str) -> Result<bool> {
        let mut profile = store.get(name)?;
        let Some(audio) = profile.audio.as_mut() else {
            return Ok(false);
        };
        let mut changed = false;
        for (kind, slot) in [
            (AudioKind::Playback, &mut audio.playback),
            (AudioKind::Recording, &mut audio.recording),
        ] {
            let Some(saved) = slot else { continue };
            if let Some(live) = self.resolve_audio(kind, saved)? {
                if live.id != saved.id || live.name != saved.name {
                    *saved = AudioDeviceRef {
                        id: live.id,
                        name: live.name,
                    };
                    changed = true;
                }
            }
        }
        if changed {
            store.upsert(profile)?;
        }
        Ok(changed)
    }

    fn set_audio_with_retry(&self, kind: AudioKind, dev: &AudioDeviceRef) -> Result<()> {
        let mut last = Error::AudioDeviceMissing(dev.name.clone());
        for attempt in 0..=self.audio_retries {
            if attempt > 0 {
                sleep(self.audio_retry_delay);
            }
            match self.resolve_audio(kind, dev) {
                Ok(Some(d)) => match self.audio.set_default(kind, &d.id) {
                    Ok(()) => return Ok(()),
                    Err(e) => last = e,
                },
                Ok(None) => last = Error::AudioDeviceMissing(dev.name.clone()),
                Err(e) => last = e,
            }
        }
        Err(last)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        AudioDevice, AvailableMonitor, DisplaySelection, DisplaySnapshot, MonitorModes,
        MonitorSummary, SelectedMonitor,
    };
    use std::cell::{Cell, RefCell};

    struct MockDisplay {
        applied: RefCell<Vec<String>>,
        fail: bool,
    }
    impl DisplayBackend for MockDisplay {
        fn monitors(&self) -> Result<Vec<MonitorSummary>> {
            Ok(vec![])
        }
        fn available_monitors(&self) -> Result<Vec<AvailableMonitor>> {
            Ok(vec![])
        }
        fn monitor_modes(&self) -> Result<Vec<MonitorModes>> {
            Ok(vec![])
        }
        fn apply_selection(&self, sel: &DisplaySelection) -> Result<()> {
            if self.fail {
                return Err(Error::Display("boom".into()));
            }
            let ids: Vec<_> = sel.monitors.iter().map(|m| m.id.clone()).collect();
            self.applied
                .borrow_mut()
                .push(format!("sel:{}", ids.join(",")));
            Ok(())
        }
        fn capture(&self) -> Result<DisplaySnapshot> {
            Ok(snap("current"))
        }
        fn apply(&self, s: &DisplaySnapshot) -> Result<()> {
            if self.fail {
                return Err(Error::Display("boom".into()));
            }
            self.applied.borrow_mut().push(s.data.to_string());
            Ok(())
        }
    }

    struct MockAudio {
        /// polls before the device "appears"
        appear_after: Cell<u32>,
        set: RefCell<Vec<(AudioKind, String)>>,
    }
    impl AudioBackend for MockAudio {
        fn devices(&self, kind: AudioKind) -> Result<Vec<AudioDevice>> {
            let n = self.appear_after.get();
            let mut v = vec![AudioDevice {
                id: "hp".into(),
                name: "Headphones".into(),
                kind,
                is_default: true,
            }];
            if n == 0 {
                v.push(AudioDevice {
                    id: "tv".into(),
                    name: "TV".into(),
                    kind,
                    is_default: false,
                });
            } else {
                self.appear_after.set(n - 1);
            }
            Ok(v)
        }
        fn set_default(&self, kind: AudioKind, id: &str) -> Result<()> {
            self.set.borrow_mut().push((kind, id.to_string()));
            Ok(())
        }
    }

    fn snap(tag: &str) -> DisplaySnapshot {
        DisplaySnapshot {
            platform: "mock".into(),
            monitors: vec![],
            data: serde_json::json!(tag),
        }
    }

    fn svc(appear_after: u32, fail: bool) -> Service<MockDisplay, MockAudio> {
        let mut s = Service::new(
            MockDisplay {
                applied: RefCell::new(vec![]),
                fail,
            },
            MockAudio {
                appear_after: Cell::new(appear_after),
                set: RefCell::new(vec![]),
            },
        );
        s.audio_retry_delay = Duration::ZERO;
        s
    }

    fn tv_profile(audio: Option<AudioSettings>) -> Profile {
        Profile {
            name: "tv".into(),
            display: Some(snap("tv")),
            selection: None,
            audio,
            hotkey: None,
        }
    }

    #[test]
    fn selection_wins_over_captured_layout() {
        let s = svc(0, false);
        let mut p = tv_profile(None);
        p.selection = Some(DisplaySelection {
            monitors: vec![SelectedMonitor {
                id: "m1".into(),
                name: "TV".into(),
                primary: true,
                mode: None,
                position: None,
            }],
        });
        s.apply(&p).unwrap();
        assert_eq!(*s.display.applied.borrow(), vec!["sel:m1".to_string()]);
        assert_eq!(p.monitor_names(), vec!["TV".to_string()]);
    }

    #[test]
    fn monitor_position_is_optional_and_round_trips() {
        // Profiles written before positions existed still load.
        let old: SelectedMonitor =
            serde_json::from_str(r#"{"id":"m1","name":"TV","primary":true}"#).unwrap();
        assert_eq!(old.position, None);
        let m = SelectedMonitor {
            position: Some(crate::Position { x: -1920, y: 136 }),
            ..old
        };
        let back: SelectedMonitor =
            serde_json::from_str(&serde_json::to_string(&m).unwrap()).unwrap();
        assert_eq!(back.position, Some(crate::Position { x: -1920, y: 136 }));
    }

    #[test]
    fn audio_only_profile_does_not_touch_displays() {
        let s = svc(0, false);
        let mut p = tv_profile(Some(tv_audio()));
        p.display = None;
        s.apply(&p).unwrap();
        assert!(s.display.applied.borrow().is_empty());
        assert_eq!(s.audio.set.borrow().len(), 1);
    }

    #[test]
    fn old_profile_json_still_loads() {
        let old = r#"{"name":"desk","display":{"platform":"windows-ccd","monitors":[],"data":{}},"audio":null}"#;
        let p: Profile = serde_json::from_str(old).unwrap();
        assert!(p.display.is_some() && p.selection.is_none() && p.hotkey.is_none());
    }

    fn tv_audio() -> AudioSettings {
        AudioSettings {
            playback: Some(AudioDeviceRef {
                id: "tv".into(),
                name: "TV".into(),
            }),
            recording: None,
        }
    }

    #[test]
    fn audio_name_ignores_port_index_prefix() {
        assert_eq!(
            normalize_audio_name("4 - Fire TV (AMD High Definition Audio Device)"),
            normalize_audio_name("2 - fire tv (AMD High Definition Audio Device)")
        );
        assert_eq!(normalize_audio_name("2nd Speakers"), "2nd speakers");
    }

    #[test]
    fn audio_resolves_by_name_when_id_changed() {
        let s = svc(0, false);
        let dev = AudioDeviceRef {
            id: "old-id".into(),
            name: "3 - TV".into(),
        };
        assert_eq!(
            s.resolve_audio(AudioKind::Playback, &dev)
                .unwrap()
                .map(|d| d.id),
            Some("tv".to_string())
        );
    }

    #[test]
    fn stale_audio_refs_are_saved_back_to_the_store() {
        let dir = std::env::temp_dir().join(format!("ds-refresh-{}", std::process::id()));
        let store = ProfileStore::new(dir.join("profiles.json"));
        let mut p = tv_profile(Some(AudioSettings {
            playback: Some(AudioDeviceRef {
                id: "old-id".into(),
                name: "3 - TV".into(),
            }),
            recording: None,
        }));
        p.name = "tv".into();
        store.upsert(p).unwrap();
        let s = svc(0, false);
        assert!(s.refresh_audio_refs(&store, "tv").unwrap());
        let saved = store.get("tv").unwrap().audio.unwrap().playback.unwrap();
        assert_eq!((saved.id.as_str(), saved.name.as_str()), ("tv", "TV"));
        // Already current: nothing more to write.
        assert!(!s.refresh_audio_refs(&store, "tv").unwrap());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn profile_without_audio_leaves_audio_alone() {
        let s = svc(0, false);
        let r = s.apply(&tv_profile(None)).unwrap();
        assert!(r.audio_errors.is_empty());
        assert!(s.audio.set.borrow().is_empty());
        assert_eq!(s.display.applied.borrow().len(), 1);
    }

    #[test]
    fn audio_is_set_after_device_appears() {
        let s = svc(3, false);
        let r = s.apply(&tv_profile(Some(tv_audio()))).unwrap();
        assert!(r.audio_errors.is_empty());
        assert_eq!(
            *s.audio.set.borrow(),
            vec![(AudioKind::Playback, "tv".to_string())]
        );
    }

    #[test]
    fn missing_audio_device_is_reported_not_fatal() {
        let mut s = svc(u32::MAX, false);
        s.audio_retries = 2;
        let r = s.apply(&tv_profile(Some(tv_audio()))).unwrap();
        assert!(r.audio_errors.is_empty());
        assert_eq!(r.pending.len(), 1);
        assert_eq!(r.pending[0].device.id, "tv");
        assert_eq!(s.display.applied.borrow().len(), 1);
    }

    #[test]
    fn pending_device_is_switched_as_soon_as_it_appears() {
        let mut s = svc(10, false);
        s.audio_retries = 1;
        let r = s.apply(&tv_profile(Some(tv_audio()))).unwrap();
        assert_eq!(r.pending.len(), 1);
        assert!(s.audio.set.borrow().is_empty());
        let mut switched = 0;
        let left = s.wait_for_audio(
            r.pending,
            Duration::from_secs(5),
            Duration::ZERO,
            &|| false,
            &mut |_| switched += 1,
        );
        assert!(left.is_empty());
        assert_eq!(switched, 1);
        assert_eq!(
            *s.audio.set.borrow(),
            vec![(AudioKind::Playback, "tv".to_string())]
        );
    }

    #[test]
    fn waiting_stops_on_cancel_or_timeout() {
        let s = svc(u32::MAX, false);
        let pending = vec![PendingAudio {
            kind: AudioKind::Playback,
            device: AudioDeviceRef {
                id: "tv".into(),
                name: "TV".into(),
            },
        }];
        let left = s.wait_for_audio(
            pending.clone(),
            Duration::from_secs(60),
            Duration::ZERO,
            &|| true,
            &mut |_| {},
        );
        assert_eq!(left.len(), 1);
        let left = s.wait_for_audio(
            pending,
            Duration::ZERO,
            Duration::ZERO,
            &|| false,
            &mut |_| {},
        );
        assert_eq!(left.len(), 1);
        assert!(s.audio.set.borrow().is_empty());
    }

    #[test]
    fn display_failure_skips_audio() {
        let s = svc(0, true);
        assert!(s.apply(&tv_profile(Some(tv_audio()))).is_err());
        assert!(s.audio.set.borrow().is_empty());
    }

    #[test]
    fn capture_records_default_audio_only_when_asked() {
        let s = svc(0, false);
        assert!(s.capture("a", false).unwrap().audio.is_none());
        let a = s.capture("a", true).unwrap().audio.unwrap();
        assert_eq!(a.playback.unwrap().id, "hp");
        assert!(s.capture(" ", true).is_err());
    }
}
