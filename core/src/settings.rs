//! Settings on disk. API keys go to Windows Credential Manager, never to the file.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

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
    /// The limit was -50 until version 2.1, which lost words of quiet microphones. Missing in older files.
    pub gate_lowered: bool,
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
    /// Local engine: a sooner answer, or a more careful one.
    pub local_fast: bool,
    pub voice_sample: String,
    /// Cloud translation is spoken by the local voice.
    pub own_speaker: bool,
    /// Who speaks in the local engine: "mine" (the recording), "trained", "man" or "woman".
    pub local_voice: String,
    /// The voice instead of a missing or silent recording: "man" or "woman".
    pub spare_voice: String,
    pub profiles: BTreeMap<String, serde_json::Value>,
    pub welcomed: bool,
}

impl Default for Settings {
    fn default() -> Self {
        let keys = [("translate", "ctrl+alt+84"), ("mute", "ctrl+alt+77"), ("overlay", "ctrl+alt+79"), ("ptt", "")];
        Self {
            ui: "he".into(), theme: "auto".into(), engine: "gemini".into(), source: "he".into(), target: "en".into(),
            recent: vec![], mic: String::new(), virtual_out: String::new(), headphones: String::new(),
            monitor: false, monitor_volume: 0.7, output_volume: 1.0, original_mix: 0.0, gate_db: -60.0, gate_lowered: true,
            denoise: true, ptt: false, echo: true, clone_voice: false, incoming: false, overlay: false,
            overlay_size: 22, hotkeys: keys.map(|(k, v)| (k.into(), v.into())).into(), glossary: BTreeMap::new(),
            daily_limit: 0, local_dir: String::new(), local_fast: true, voice_sample: String::new(), own_speaker: false, local_voice: "mine".into(), spare_voice: "man".into(), profiles: BTreeMap::new(),
            welcomed: false,
        }
    }
}

pub const PROFILE: [&str; 9] = ["engine", "source", "target", "original_mix", "monitor", "gate_db", "denoise", "ptt", "incoming"];

pub const NAME: &str = "RustyTranslationNow";
/// The name of the app until version 2.0. Its settings and keys are taken over.
const OLD_NAME: &str = "LiveTranslate";

fn data() -> PathBuf {
    let from = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let home = || from("HOME").unwrap_or_default();
    if cfg!(windows) { from("LOCALAPPDATA").unwrap_or_default() }
    else if cfg!(target_os = "macos") { home().join("Library/Application Support") }
    else { from("XDG_DATA_HOME").unwrap_or_else(|| home().join(".local/share")) }
}

pub fn dir() -> PathBuf {
    let base = std::env::var_os("RUSTYTRANSLATIONNOW_HOME").map(PathBuf::from).or_else(portable).unwrap_or_else(|| data().join(NAME));
    let _ = std::fs::create_dir_all(&base);
    base
}

/// The folder "data" next to the program, when `portable.txt` is there and the folder can be written.
pub fn portable() -> Option<PathBuf> {
    static FOLDER: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    FOLDER.get_or_init(|| portable_in(std::env::current_exe().ok()?.parent()?)).clone()
}

fn portable_in(program: &Path) -> Option<PathBuf> {
    let data = program.join("data");
    let probe = data.join("write.test");
    let good = program.join("portable.txt").exists() && std::fs::create_dir_all(&data).is_ok() && std::fs::write(&probe, "").is_ok();
    let _ = std::fs::remove_file(probe);
    good.then_some(data)
}

/// Once, at the first start after the change of name: copies the settings, today's usage and
/// the voice recording. The old folder is left as it was. Returns whether something was taken.
pub fn take_over() -> Result<bool> {
    if std::env::var_os("RUSTYTRANSLATIONNOW_HOME").is_some() || portable().is_some() {
        return Ok(false);
    }
    take_over_from(&data().join(OLD_NAME), &dir())
}

fn take_over_from(old: &Path, new: &Path) -> Result<bool> {
    if new.join("config.json").exists() {
        return Ok(false);
    }
    let Ok(text) = std::fs::read_to_string(old.join("config.json")) else { return Ok(false) };
    let mut s = Settings::stored(&serde_json::from_str(&text).unwrap_or_default());
    if old.join("usage.json").exists() {
        std::fs::copy(old.join("usage.json"), new.join("usage.json"))?;
    }
    if let Some(file) = Path::new(&s.voice_sample).strip_prefix(old).ok().filter(|f| old.join(f).is_file()) {
        let to = new.join(file.file_name().unwrap_or_default());
        std::fs::copy(old.join(file), &to)?;
        s.voice_sample = to.to_string_lossy().into_owned();
    }
    // Several gigabytes with fixed paths inside, so the engine is used where it is.
    if s.local_dir.is_empty() && crate::local::installed(&old.join("LocalEngine")) {
        s.local_dir = old.join("LocalEngine").to_string_lossy().into_owned();
    }
    s.save_to(new)?; // last: its presence means that everything was taken
    Ok(true)
}

/// The languages of the window. English is for everyone else.
pub const UI: [&str; 7] = ["he", "en", "de", "ja", "pl", "ru", "uk"];

/// The language of the system, for the first start.
fn system_ui() -> String {
    #[cfg(windows)]
    {
        let mut name = [0u16; 85];
        let n = unsafe { windows_sys::Win32::Globalization::GetUserDefaultLocaleName(name.as_mut_ptr(), name.len() as i32) };
        let name = String::from_utf16_lossy(&name[..(n.max(1) - 1) as usize]);
        UI.iter().find(|c| name.split('-').next() == Some(**c)).unwrap_or(&"en").to_string()
    }
    #[cfg(not(windows))]
    {
        // A Mac program that is opened from its icon has no LANG.
        let mac = || std::process::Command::new("defaults").args(["read", "-g", "AppleLocale"]).output().ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned());
        let name = if cfg!(target_os = "macos") { mac() } else {
            ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|n| std::env::var(n).ok().filter(|v| !v.is_empty()))
        }.unwrap_or_default();
        UI.iter().find(|c| name.split(['_', '-', '.']).next() == Some(**c)).unwrap_or(&"en").to_string()
    }
}

impl Settings {
    pub fn load() -> Self {
        let Ok(text) = std::fs::read_to_string(dir().join("config.json")) else {
            return Self { ui: system_ui(), ..Self::default() };
        };
        let stored: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
        Self::stored(&stored)
    }

    /// A saved file. The old limit is replaced once, and only where the user never changed it.
    fn stored(file: &serde_json::Value) -> Self {
        let mut s = Self::default().merged(file);
        if file.get("gate_lowered").is_none() {
            if s.gate_db == -50.0 { s.gate_db = -60.0; }
            for p in s.profiles.values_mut() {
                if p["gate_db"] == -50.0 { p["gate_db"] = (-60.0).into(); }
            }
        }
        s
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
        self.save_to(&dir())
    }

    fn save_to(&self, folder: &Path) -> Result<()> {
        let path = folder.join("config.json");
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self)?)?;
        std::fs::rename(tmp, path)?;
        Ok(())
    }

    pub fn profile(&self) -> serde_json::Value {
        let all = serde_json::to_value(self).unwrap_or_default();
        PROFILE.iter().map(|k| (k.to_string(), all[*k].clone())).collect::<serde_json::Map<_, _>>().into()
    }

    /// The built-in voice that speaks, or that waits in reserve.
    pub fn built_in_voice(&self) -> &'static str {
        let name = if ["mine", "trained"].contains(&self.local_voice.as_str()) { &self.spare_voice } else { &self.local_voice };
        if name == "woman" { "woman" } else { "man" }
    }

    /// The trained voice, when it was chosen and exists: what was learned, and its clip.
    pub fn trained_voice(&self) -> Option<(PathBuf, PathBuf)> {
        if self.local_voice == "trained" { crate::voice::trained() } else { None }
    }

    /// The recording, when it was chosen and exists.
    pub fn own_voice(&self) -> &str {
        if self.local_voice == "mine" { &self.voice_sample } else { "" }
    }

    pub fn local_root(&self) -> PathBuf {
        if self.local_dir.is_empty() { dir().join("LocalEngine") } else { PathBuf::from(&self.local_dir) }
    }
}

#[cfg(windows)]
pub fn key(engine: &str) -> String {
    let read = |app: &str| keyring::Entry::new(app, engine).and_then(|e| e.get_password()).unwrap_or_default();
    let now = read(NAME);
    if !now.is_empty() {
        return now;
    }
    let old = Some(read(OLD_NAME)).filter(|k| !k.is_empty()).or_else(|| python_key(engine)).unwrap_or_default();
    if !old.is_empty() {
        if let Err(e) = keyring::Entry::new(NAME, engine).and_then(|n| n.set_password(&old)) {
            log::warn!("a key could not be copied to its new name: {e}");
        }
    }
    old
}

/// The first version, in Python, kept its keys under other names: the last one under the name
/// of the app with the engine as its user, and the ones before it as "engine@app".
#[cfg(windows)]
fn python_entries(engine: &str) -> Vec<keyring::Entry> {
    [OLD_NAME.to_string(), format!("{engine}@{OLD_NAME}")].iter().filter_map(|target| {
        let entry = keyring::Entry::new_with_target(target, OLD_NAME, engine).ok()?;
        let user = entry.get_attributes().ok()?.get("username").cloned();
        (user.as_deref() == Some(engine)).then_some(entry)
    }).collect()
}

#[cfg(windows)]
fn python_key(engine: &str) -> Option<String> {
    python_entries(engine).iter().find_map(|e| e.get_password().ok().filter(|k| !k.is_empty()))
}

#[cfg(windows)]
pub fn set_key(engine: &str, value: &str) -> Result<()> {
    if !value.is_empty() {
        return Ok(keyring::Entry::new(NAME, engine)?.set_password(value)?);
    }
    // Under both names, or the old one would bring the key back.
    for app in [NAME, OLD_NAME] {
        match keyring::Entry::new(app, engine)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => {}
            Err(e) => return Err(e.into()),
        }
    }
    for entry in python_entries(engine) {
        entry.delete_credential()?;
    }
    Ok(())
}

/// Kept in the Keychain of macOS, or in the password store of the Linux desktop. Never in a file.
#[cfg(not(windows))]
pub fn key(engine: &str) -> String {
    match keyring::Entry::new(NAME, engine).and_then(|e| e.get_password()) {
        Ok(key) => key,
        Err(keyring::Error::NoEntry) => String::new(),
        Err(e) => { log::warn!("the password store: {e}"); String::new() }
    }
}

#[cfg(not(windows))]
pub fn set_key(engine: &str, value: &str) -> Result<()> {
    let entry = keyring::Entry::new(NAME, engine)?;
    if !value.is_empty() { return Ok(entry.set_password(value)?); }
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(e.into()),
    }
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
    fn portable_only_with_its_file() {
        let root = std::env::temp_dir().join(format!("lt-portable-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        assert_eq!(portable_in(&root), None);
        std::fs::write(root.join("portable.txt"), "").unwrap();
        assert_eq!(portable_in(&root), Some(root.join("data")));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn bad_values_do_not_lose_the_good_ones() {
        let s = Settings::default().merged(&serde_json::json!({"target": 5, "gate_db": -40, "nope": 1, "source": "ru"}));
        assert_eq!((s.target.as_str(), s.gate_db, s.source.as_str()), ("en", -40.0, "ru"));
    }

    #[test]
    fn the_old_microphone_limit_is_replaced_once() {
        let limit = |file| { let s = Settings::stored(&file); (s.gate_db, s.profiles.get("a").map(|p| p["gate_db"].as_f64().unwrap())) };
        assert_eq!(limit(serde_json::json!({"gate_db": -50.0, "profiles": {"a": {"gate_db": -50.0}}})), (-60.0, Some(-60.0)));
        assert_eq!(limit(serde_json::json!({"gate_db": -35.0})).0, -35.0);
        assert_eq!(limit(serde_json::json!({"gate_db": -50.0, "gate_lowered": true})).0, -50.0);
    }

    #[test]
    fn takes_over_the_data_of_the_old_name_once() {
        let base = std::env::temp_dir().join(format!("rtn-move-{}", std::process::id()));
        let (old, new) = (base.join("LiveTranslate"), base.join("RustyTranslationNow"));
        std::fs::create_dir_all(&old).unwrap();
        std::fs::create_dir_all(&new).unwrap();
        assert!(!take_over_from(&old, &new).unwrap()); // a new user has nothing to take
        std::fs::write(old.join("my-voice.wav"), "sound").unwrap();
        let mine = Settings { target: "ru".into(), voice_sample: old.join("my-voice.wav").to_string_lossy().into(), ..Default::default() };
        mine.save_to(&old).unwrap();
        assert!(take_over_from(&old, &new).unwrap());
        let read = || Settings::default().merged(&serde_json::from_str(&std::fs::read_to_string(new.join("config.json")).unwrap()).unwrap());
        assert_eq!(read().target, "ru");
        assert_eq!(std::fs::read_to_string(read().voice_sample).unwrap(), "sound");
        assert!(Path::new(&read().voice_sample).starts_with(&new) && old.join("my-voice.wav").exists());
        Settings { target: "de".into(), ..Default::default() }.save_to(&new).unwrap();
        assert!(!take_over_from(&old, &new).unwrap());
        assert_eq!(read().target, "de");
        std::fs::remove_dir_all(&base).unwrap();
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
