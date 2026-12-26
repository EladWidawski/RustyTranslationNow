//! Settings on disk. API keys go to Windows Credential Manager, never to the file.
use std::collections::BTreeMap;
use std::path::PathBuf;

use anyhow::Result;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub ui: String,
    pub theme: String,
    pub engine: String,
    pub source: String,
    pub target: String,
    pub recent: Vec<String>,
    pub mic: String,
    pub virtual_out: String,
    pub headphones: String,
    pub monitor: bool,
    pub monitor_volume: f32,
    pub output_volume: f32,
    pub original_mix: f32,
    pub gate_db: f32,
    pub denoise: bool,
    pub ptt: bool,
    pub echo: bool,
    pub clone_voice: bool,
    pub incoming: bool,
    pub overlay: bool,
    pub overlay_size: u32,
    pub hotkeys: BTreeMap<String, String>,
    pub glossary: BTreeMap<String, String>,
    /// Minutes per day on engines that cost money; 0 means no limit.
    pub daily_limit: u32,
    pub local_dir: String,
    pub voice_sample: String,
    pub profiles: BTreeMap<String, serde_json::Value>,
    pub welcomed: bool,
}

impl Default for Settings {
    fn default() -> Self {
        let keys = [("translate", "ctrl+alt+84"), ("mute", "ctrl+alt+77"), ("overlay", "ctrl+alt+79"), ("ptt", "")];
        Self {
            ui: "he".into(), theme: "auto".into(), engine: "gemini".into(), source: "he".into(), target: "en".into(),
            recent: vec![], mic: String::new(), virtual_out: String::new(), headphones: String::new(),
            monitor: false, monitor_volume: 0.7, output_volume: 1.0, original_mix: 0.0, gate_db: -50.0,
            denoise: true, ptt: false, echo: true, clone_voice: false, incoming: false, overlay: false,
            overlay_size: 22, hotkeys: keys.map(|(k, v)| (k.into(), v.into())).into(), glossary: BTreeMap::new(),
            daily_limit: 0, local_dir: String::new(), voice_sample: String::new(), profiles: BTreeMap::new(),
            welcomed: false,
        }
    }
}

pub const PROFILE: [&str; 9] = ["engine", "source", "target", "original_mix", "monitor", "gate_db", "denoise", "ptt", "incoming"];

pub fn dir() -> PathBuf {
    let base = std::env::var_os("LIVETRANSLATE_HOME").map(PathBuf::from).unwrap_or_else(|| {
        std::env::var_os("LOCALAPPDATA").or_else(|| std::env::var_os("HOME")).map(PathBuf::from)
            .unwrap_or_default().join("LiveTranslate")
    });
    let _ = std::fs::create_dir_all(&base);
    base
}

impl Settings {
    pub fn load() -> Self {
        let Ok(text) = std::fs::read_to_string(dir().join("config.json")) else { return Self::default() };
        let stored: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
        Self::default().merged(&stored)
    }

    /// Applies each field that has the right type and ignores the rest.
    pub fn merged(&self, patch: &serde_json::Value) -> Self {
        let mut now = self.clone();
        for (k, v) in patch.as_object().into_iter().flatten() {
            let mut value = serde_json::to_value(&now).unwrap_or_default();
            if value.get(k).is_none() {
                continue;
            }
            value[k] = v.clone();
            if let Ok(next) = serde_json::from_value(value) {
                now = next;
            }
        }
        now
    }

    pub fn save(&self) -> Result<()> {
        let path = dir().join("config.json");
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self)?)?;
        std::fs::rename(tmp, path)?;
        Ok(())
    }

    pub fn profile(&self) -> serde_json::Value {
        let all = serde_json::to_value(self).unwrap_or_default();
        PROFILE.iter().map(|k| (k.to_string(), all[*k].clone())).collect::<serde_json::Map<_, _>>().into()
    }

    pub fn local_root(&self) -> PathBuf {
        if self.local_dir.is_empty() { dir().join("LocalEngine") } else { PathBuf::from(&self.local_dir) }
    }
}

#[cfg(windows)]
pub fn key(engine: &str) -> String {
    keyring::Entry::new("LiveTranslate", engine).and_then(|e| e.get_password()).unwrap_or_default()
}

#[cfg(windows)]
pub fn set_key(engine: &str, value: &str) -> Result<()> {
    let entry = keyring::Entry::new("LiveTranslate", engine)?;
    if value.is_empty() {
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.into()),
        }
    } else {
        Ok(entry.set_password(value)?)
    }
}

// Other systems are for development only: keys live until the app closes.
#[cfg(not(windows))]
static KEYS: std::sync::Mutex<BTreeMap<String, String>> = std::sync::Mutex::new(BTreeMap::new());

#[cfg(not(windows))]
pub fn key(engine: &str) -> String {
    KEYS.lock().unwrap().get(engine).cloned().or_else(|| std::env::var("LIVETRANSLATE_TEST_KEY").ok()).unwrap_or_default()
}

#[cfg(not(windows))]
pub fn set_key(engine: &str, value: &str) -> Result<()> {
    KEYS.lock().unwrap().insert(engine.into(), value.into());
    Ok(())
}

/// Seconds sent to each cloud engine today. Counted here, not by the provider.
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct Usage {
    pub day: u64,
    pub seconds: BTreeMap<String, f64>,
}

fn today() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() / 86_400).unwrap_or(0)
}

impl Usage {
    pub fn load() -> Self {
        let stored = std::fs::read_to_string(dir().join("usage.json")).ok()
            .and_then(|t| serde_json::from_str::<Usage>(&t).ok()).unwrap_or_default();
        if stored.day == today() { stored } else { Usage { day: today(), ..Default::default() } }
    }

    pub fn add(&mut self, engine: &str, seconds: f64) {
        if self.day != today() {
            *self = Usage { day: today(), ..Default::default() };
        }
        *self.seconds.entry(engine.into()).or_default() += seconds;
    }

    pub fn of(&self, engine: &str) -> f64 {
        self.seconds.get(engine).copied().unwrap_or(0.0)
    }

    pub fn save(&self) {
        if let Ok(text) = serde_json::to_string(self) {
            let _ = std::fs::write(dir().join("usage.json"), text);
        }
    }
}

/// US dollars per minute, or None when the engine is free.
pub fn price(engine: &str) -> Option<f64> {
    match engine { "openai" => Some(0.034), "palabra" => Some(0.04), _ => None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bad_values_do_not_lose_the_good_ones() {
        let s = Settings::default().merged(&serde_json::json!({"target": 5, "gate_db": -40, "nope": 1, "source": "ru"}));
        assert_eq!((s.target.as_str(), s.gate_db, s.source.as_str()), ("en", -40.0, "ru"));
    }

    #[test]
    fn profile_round_trip() {
        let mut s = Settings { target: "fr".into(), ..Default::default() };
        let p = s.profile();
        s.target = "de".into();
        assert_eq!(s.merged(&p).target, "fr");
        assert!(p.get("mic").is_none());
    }
}
