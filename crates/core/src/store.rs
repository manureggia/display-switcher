use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::model::Profile;

/// JSON file holding all profiles. Writes are atomic (tmp file + rename).
pub struct ProfileStore {
    path: PathBuf,
}

impl ProfileStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load(&self) -> Result<Vec<Profile>> {
        match fs::read_to_string(&self.path) {
            Ok(text) if text.trim().is_empty() => Ok(Vec::new()),
            Ok(text) => Ok(serde_json::from_str(&text)?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(e) => Err(e.into()),
        }
    }

    fn save_all(&self, profiles: &[Profile]) -> Result<()> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = self.path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_string_pretty(profiles)?)?;
        fs::rename(&tmp, &self.path)?;
        Ok(())
    }

    pub fn get(&self, name: &str) -> Result<Profile> {
        self.load()?
            .into_iter()
            .find(|p| p.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| Error::ProfileNotFound(name.to_string()))
    }

    /// Insert, or replace the profile with the same (case-insensitive) name.
    pub fn upsert(&self, profile: Profile) -> Result<()> {
        if profile.name.trim().is_empty() {
            return Err(Error::EmptyName);
        }
        let mut all = self.load()?;
        match all
            .iter_mut()
            .find(|p| p.name.eq_ignore_ascii_case(&profile.name))
        {
            Some(slot) => *slot = profile,
            None => all.push(profile),
        }
        self.save_all(&all)
    }

    pub fn remove(&self, name: &str) -> Result<()> {
        let mut all = self.load()?;
        let before = all.len();
        all.retain(|p| !p.name.eq_ignore_ascii_case(name));
        if all.len() == before {
            return Err(Error::ProfileNotFound(name.to_string()));
        }
        self.save_all(&all)
    }

    /// Rename a profile; fails if `new` already exists (other than itself).
    pub fn rename(&self, old: &str, new: &str) -> Result<()> {
        if new.trim().is_empty() {
            return Err(Error::EmptyName);
        }
        let mut all = self.load()?;
        if !old.eq_ignore_ascii_case(new) && all.iter().any(|p| p.name.eq_ignore_ascii_case(new)) {
            return Err(Error::Storage(format!("profile '{new}' already exists")));
        }
        let p = all
            .iter_mut()
            .find(|p| p.name.eq_ignore_ascii_case(old))
            .ok_or_else(|| Error::ProfileNotFound(old.to_string()))?;
        p.name = new.to_string();
        self.save_all(&all)
    }
}

/// Default profiles file: `%APPDATA%\display-switcher\profiles.json` on
/// Windows, `$XDG_CONFIG_HOME` or `~/.config` elsewhere.
pub fn default_store_path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("display-switcher").join("profiles.json")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AudioDeviceRef, AudioSettings, DisplaySnapshot};

    fn profile(name: &str) -> Profile {
        Profile {
            name: name.into(),
            display: Some(DisplaySnapshot {
                platform: "mock".into(),
                monitors: vec![],
                data: serde_json::json!({"k": 1}),
            }),
            selection: None,
            hotkey: None,
            audio: Some(AudioSettings {
                playback: Some(AudioDeviceRef {
                    id: "x".into(),
                    name: "X".into(),
                }),
                recording: None,
            }),
        }
    }

    fn store(tag: &str) -> ProfileStore {
        let dir = std::env::temp_dir().join(format!("ds-test-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        ProfileStore::new(dir.join("profiles.json"))
    }

    #[test]
    fn roundtrip_upsert_get_remove() {
        let s = store("rt");
        assert!(s.load().unwrap().is_empty());
        s.upsert(profile("Desk")).unwrap();
        s.upsert(profile("TV")).unwrap();
        let mut d2 = profile("desk");
        d2.audio = None;
        s.upsert(d2).unwrap();
        let all = s.load().unwrap();
        assert_eq!(all.len(), 2);
        assert!(s.get("DESK").unwrap().audio.is_none());
        s.remove("tv").unwrap();
        assert!(matches!(s.remove("tv"), Err(Error::ProfileNotFound(_))));
        assert_eq!(s.load().unwrap().len(), 1);
    }

    #[test]
    fn rename_and_validation() {
        let s = store("rn");
        s.upsert(profile("A")).unwrap();
        s.upsert(profile("B")).unwrap();
        assert!(s.rename("A", "b").is_err());
        s.rename("A", "C").unwrap();
        assert!(s.get("C").is_ok());
        assert!(matches!(s.upsert(profile("  ")), Err(Error::EmptyName)));
    }
}
