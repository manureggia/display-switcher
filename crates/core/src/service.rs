use std::thread::sleep;
use std::time::Duration;

use crate::backend::{AudioBackend, DisplayBackend};
use crate::error::{Error, Result};
use crate::model::{AudioDeviceRef, AudioKind, AudioSettings, Profile};

/// Outcome of applying a profile. Display failure aborts; audio problems are
/// reported here because the display layout has already been changed.
#[derive(Debug, Default)]
pub struct ApplyReport {
    pub audio_errors: Vec<String>,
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
            display: self.display.capture()?,
            audio,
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
        self.display.apply(&profile.display)?;
        let mut report = ApplyReport::default();
        if let Some(audio) = &profile.audio {
            for (kind, dev) in [
                (AudioKind::Playback, &audio.playback),
                (AudioKind::Recording, &audio.recording),
            ] {
                if let Some(dev) = dev {
                    if let Err(e) = self.set_audio_with_retry(kind, dev) {
                        report.audio_errors.push(e.to_string());
                    }
                }
            }
        }
        Ok(report)
    }

    fn set_audio_with_retry(&self, kind: AudioKind, dev: &AudioDeviceRef) -> Result<()> {
        let mut last = Error::AudioDeviceMissing(dev.name.clone());
        for attempt in 0..=self.audio_retries {
            if attempt > 0 {
                sleep(self.audio_retry_delay);
            }
            let present = self
                .audio
                .devices(kind)
                .map(|list| list.iter().any(|d| d.id == dev.id));
            match present {
                Ok(true) => match self.audio.set_default(kind, &dev.id) {
                    Ok(()) => return Ok(()),
                    Err(e) => last = e,
                },
                Ok(false) => last = Error::AudioDeviceMissing(dev.name.clone()),
                Err(e) => last = e,
            }
        }
        Err(last)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AudioDevice, DisplaySnapshot, MonitorSummary};
    use std::cell::{Cell, RefCell};

    struct MockDisplay {
        applied: RefCell<Vec<String>>,
        fail: bool,
    }
    impl DisplayBackend for MockDisplay {
        fn monitors(&self) -> Result<Vec<MonitorSummary>> {
            Ok(vec![])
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
            display: snap("tv"),
            audio,
        }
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
        assert_eq!(r.audio_errors.len(), 1);
        assert_eq!(s.display.applied.borrow().len(), 1);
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
