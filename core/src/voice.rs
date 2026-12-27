//! "Training my voice": guided reading, a check of each recording, training on this computer,
//! and a backup. Everything stays in one folder and nothing is sent anywhere.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Result};
use serde::Serialize;
use serde_json::{json, Value};

use crate::audio::{Input, Want};
use crate::{dsp, local};

/// Training can start here; the reading as a whole gives more.
pub const ENOUGH: f32 = 180.0;
const LONGEST: f32 = 19.0; // the voice model takes 2 to 20 seconds
const SHORTEST: f32 = 2.0;

pub fn folder() -> PathBuf {
    crate::settings::dir().join("MyVoice")
}

/// The languages that have sentences to read. The local voice speaks all of them.
pub const LANGS: [&str; 7] = ["he", "en", "de", "ru", "ar", "es", "fr"];

/// One of ours, because the name also becomes part of a file name.
fn known(lang: &str) -> &'static str {
    LANGS.iter().find(|l| **l == lang).unwrap_or(&"en")
}

/// The sentences to read.
pub fn reading(lang: &str) -> Vec<String> {
    let all: Value = serde_json::from_str(include_str!("../voices/reading.json")).expect("reading.json");
    serde_json::from_value(all[known(lang)].clone()).expect("reading.json")
}

/// The same sentence before and after training: "before-en".
fn samples() -> impl Iterator<Item = String> {
    LANGS.iter().flat_map(|l| ["before", "after"].map(|k| format!("{k}-{l}")))
}

fn file(lang: &str, index: usize) -> String {
    format!("{}-{:03}.wav", known(lang), index + 1)
}

/// Mono PCM16 with its rate, as this app writes it.
pub fn wav(data: &[i16], rate: u32) -> Vec<u8> {
    let size = data.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + size as usize);
    out.extend(b"RIFF");
    out.extend((36 + size).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend([1u8, 0, 1, 0]); // PCM, one channel
    out.extend(rate.to_le_bytes());
    out.extend((rate * 2).to_le_bytes());
    out.extend([2u8, 0, 16, 0]);
    out.extend(b"data");
    out.extend(size.to_le_bytes());
    data.iter().for_each(|v| out.extend(v.to_le_bytes()));
    out
}

fn seconds(path: &Path) -> Option<f32> {
    use std::io::Read;
    let mut head = [0u8; 44];
    std::fs::File::open(path).ok()?.read_exact(&mut head).ok()?;
    let number = |at: usize| u32::from_le_bytes(head[at..at + 4].try_into().unwrap()) as f32;
    (&head[..4] == b"RIFF" && number(28) > 0.0).then(|| number(40) / number(28))
}

/// The recording without the silence around it, at an even loudness, or a code for what is wrong.
pub fn judge(sound: &[f32], rate: usize, text: &str) -> Result<Vec<f32>, &'static str> {
    let peak = sound.iter().fold(0f32, |a, v| a.max(v.abs()));
    if peak < 0.02 { return Err("v_quiet"); }
    let clipped = sound.iter().filter(|v| v.abs() > 0.985).count();
    if clipped as f32 > sound.len() as f32 * 0.0005 { return Err("v_loud"); }
    let size = rate / 50;
    let levels: Vec<f32> = sound.chunks_exact(size).map(dsp::db).collect();
    let mut sorted = levels.clone();
    sorted.sort_by(f32::total_cmp);
    let at = |share: f32| sorted[((sorted.len().max(1) - 1) as f32 * share) as usize];
    if sorted.is_empty() { return Err("v_short"); }
    let (noise, voice) = (at(0.04), at(0.9));
    let edge = (voice - 28.0).max(noise + 6.0);
    // Speech lasts for several frames. A click does not.
    let spoken = |w: &[f32]| w.iter().filter(|l| **l > edge).count() >= 4;
    let first = levels.windows(6).position(spoken).ok_or("v_quiet")?;
    let last = levels.windows(6).rposition(spoken).ok_or("v_quiet")? + 6;
    let length = (last - first) as f32 / 50.0;
    let letters = text.chars().filter(|c| c.is_alphanumeric()).count() as f32;
    if length < SHORTEST || letters / length > 24.0 { return Err("v_short"); }
    if length > LONGEST || letters / length < 3.5 { return Err("v_long"); }
    if voice - noise < 22.0 { return Err("v_noise"); }
    let pad = rate / 7;
    let cut = &sound[(first * size).saturating_sub(pad)..(last * size + pad).min(sound.len())];
    Ok(cut.iter().map(|v| v * 0.7 / peak).collect())
}

/// Records one sentence until `stop`, and keeps it only when it is good.
pub fn record(mic: &str, lang: &str, index: usize, stop: &AtomicBool) -> Result<()> {
    let text = reading(lang).get(index).cloned().ok_or_else(|| anyhow!("no such sentence"))?;
    let mut input = Input::open(Want::Named(mic))?;
    let (rate, start, mut sound) = (input.rate, Instant::now(), vec![]);
    while !stop.load(Relaxed) && start.elapsed().as_secs_f32() < LONGEST + 3.0 {
        std::thread::sleep(Duration::from_millis(20));
        input.read(&mut sound);
        if !input.alive() { bail!("no_mic"); }
    }
    std::thread::sleep(Duration::from_millis(80)); // the end of the last word
    input.read(&mut sound);
    keep(&folder(), &sound, rate, lang, index, &text)
}

fn keep(folder: &Path, sound: &[f32], rate: usize, lang: &str, index: usize, text: &str) -> Result<()> {
    let good = judge(sound, rate, text).map_err(|code| anyhow!(code))?;
    std::fs::create_dir_all(folder)?;
    Ok(std::fs::write(folder.join(file(lang, index)), wav(&dsp::to_i16(&good), rate as u32))?)
}

#[derive(Serialize)]
pub struct State {
    pub texts: Vec<String>,
    /// Seconds of each recorded sentence in this language, 0 when it is missing.
    pub lines: Vec<f32>,
    pub langs: [&'static str; 7],
    /// Seconds in all languages.
    pub total: f32,
    pub enough: f32,
    pub trained: bool,
    /// A training was stopped and can go on.
    pub paused: bool,
    pub result: Value,
    /// Samples that exist, such as "before-en".
    pub samples: Vec<String>,
    pub folder: PathBuf,
}

pub fn state(lang: &str) -> State {
    state_in(&folder(), lang)
}

fn state_in(folder: &Path, lang: &str) -> State {
    let times = |lang: &str| (0..reading(lang).len()).map(|i| seconds(&folder.join(file(lang, i))).unwrap_or(0.0)).collect::<Vec<_>>();
    let lines = times(lang);
    let total = LANGS.iter().flat_map(|l| times(l)).sum();
    State {
        texts: reading(lang), langs: LANGS, total, lines, enough: ENOUGH,
        trained: adapter_in(folder).is_some(),
        paused: folder.join("state.pt").exists(),
        result: std::fs::read_to_string(folder.join("result.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null),
        samples: samples().filter(|n| folder.join(format!("{n}.wav")).exists()).collect(),
        folder: folder.into(),
    }
}

/// A finished training: the changes to the model and the clip that it belongs to.
pub fn trained() -> Option<(PathBuf, PathBuf)> {
    adapter_in(&folder())
}

fn adapter_in(folder: &Path) -> Option<(PathBuf, PathBuf)> {
    let (adapter, clip) = (folder.join("adapter.safetensors"), folder.join("reference.wav"));
    (folder.join("result.json").exists() && adapter.exists() && clip.exists()).then_some((adapter, clip))
}

/// A recording ("line-3") or a sample ("after-en").
pub fn listen(name: &str, lang: &str) -> Result<Vec<u8>> {
    let name = match name.strip_prefix("line-").and_then(|n| n.parse().ok()) {
        Some(index) => file(lang, index),
        None if samples().any(|s| s == name) => format!("{name}.wav"),
        None => bail!("no such recording"),
    };
    std::fs::read(folder().join(name)).map_err(|e| anyhow!("voice_gone: {e}"))
}

pub fn forget(lang: &str, index: usize) -> Result<()> {
    Ok(std::fs::remove_file(folder().join(file(lang, index)))?)
}

/// Runs until the training ends or `stop`. A later call goes on from there.
pub fn train(root: &Path, progress: &dyn Fn(Value), stop: &AtomicBool) -> Result<()> {
    if !local::installed(root) { bail!("local_missing"); }
    let folder = folder();
    let mut lines = vec![];
    let mut total = 0.0;
    for lang in LANGS {
        for (i, text) in reading(lang).iter().enumerate() {
            if let Some(s) = seconds(&folder.join(file(lang, i))) {
                total += s;
                lines.push(json!({"file": file(lang, i), "text": text, "language": lang}));
            }
        }
    }
    if total < ENOUGH { bail!("train_few"); }
    // The result of an earlier training no longer belongs to these recordings.
    let list = Value::from(lines).to_string();
    if std::fs::read_to_string(folder.join("lines.json")).ok().as_ref() != Some(&list) {
        let _ = std::fs::remove_file(folder.join("state.pt"));
    }
    std::fs::write(folder.join("lines.json"), list)?;
    let flag = folder.join("stop");
    let _ = std::fs::remove_file(&flag);
    local::train(root, &folder, &|m| {
        if stop.load(Relaxed) { let _ = std::fs::write(&flag, ""); }
        progress(m)
    }, &|| if stop.load(Relaxed) && !flag.exists() { let _ = std::fs::write(&flag, ""); })?;
    let _ = std::fs::remove_file(&flag);
    Ok(())
}

/// Windows has tar built in since version 1803. It writes and reads zip files.
fn tar(arguments: &[&std::ffi::OsStr]) -> Result<()> {
    let out = local::hidden(std::process::Command::new("tar").args(arguments)).output()?;
    if !out.status.success() { bail!("{}", String::from_utf8_lossy(&out.stderr).trim()); }
    Ok(())
}

pub fn export(to: &Path) -> Result<()> {
    export_from(&folder(), to)
}

fn export_from(folder: &Path, to: &Path) -> Result<()> {
    if !folder.is_dir() { bail!("voice_empty"); }
    tar(&["-a".as_ref(), "-cf".as_ref(), to.as_ref(), "--exclude".as_ref(), "state.pt".as_ref(), "-C".as_ref(), folder.as_ref(), ".".as_ref()])
}

/// Takes over a backup. What was here before is replaced only after the backup was read well.
pub fn import(from: &Path) -> Result<()> {
    import_to(&folder(), from)
}

fn import_to(folder: &Path, from: &Path) -> Result<()> {
    let fresh = folder.with_extension("new");
    let _ = std::fs::remove_dir_all(&fresh);
    std::fs::create_dir_all(&fresh)?;
    let read = tar(&["-xf".as_ref(), from.as_ref(), "-C".as_ref(), fresh.as_ref()]);
    let known = |name: &str| ["lines.json", "result.json", "adapter.safetensors", "reference.wav"].contains(&name)
        || (name.ends_with(".wav") && ["before", "after"].iter().chain(&LANGS).any(|p| name.starts_with(&format!("{p}-"))));
    let good = read.is_ok() && std::fs::read_dir(&fresh)?.flatten().all(|f| f.path().is_file() && known(&f.file_name().to_string_lossy()))
        && std::fs::read_dir(&fresh)?.next().is_some();
    if !good {
        let _ = std::fs::remove_dir_all(&fresh);
        bail!("voice_backup");
    }
    let old = folder.with_extension("old");
    let _ = std::fs::remove_dir_all(&old);
    if folder.exists() { std::fs::rename(folder, &old)?; }
    if let Err(e) = std::fs::rename(&fresh, folder) {
        let _ = std::fs::rename(&old, folder);
        return Err(e.into());
    }
    let _ = std::fs::remove_dir_all(&old);
    Ok(())
}

/// Deletes the recordings and what was learned from them.
pub fn delete() -> Result<()> {
    let folder = folder();
    if folder.exists() { std::fs::remove_dir_all(&folder)?; }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: usize = 16_000;

    /// Half a second of room, syllables, half a second of room.
    fn speech(length: f32, loud: f32, noise: f32) -> Vec<f32> {
        let total = ((length + 1.0) * RATE as f32) as usize;
        (0..total).map(|i| {
            let t = i as f32 / RATE as f32 - 0.5;
            let on = t > 0.0 && t < length && (t * 4.0).fract() < 0.8;
            let hiss = ((i * 7919 % 1000) as f32 / 500.0 - 1.0) * noise;
            hiss + if on { (t * 900.0).sin() * loud } else { 0.0 }
        }).collect()
    }

    #[test]
    fn good_and_bad_recordings() {
        let text = "I like to drink coffee in the morning, but in the afternoon I usually have tea.";
        let good = judge(&speech(5.0, 0.4, 0.001), RATE, text).unwrap();
        assert!((5.0..5.5).contains(&(good.len() as f32 / RATE as f32)), "{}", good.len());
        assert!((good.iter().fold(0f32, |a, v| a.max(v.abs())) - 0.7).abs() < 0.01);
        assert_eq!(judge(&speech(5.0, 0.004, 0.0001), RATE, text), Err("v_quiet"));
        assert_eq!(judge(&speech(5.0, 0.4, 0.08), RATE, text), Err("v_noise"));
        assert_eq!(judge(&speech(1.2, 0.4, 0.001), RATE, text), Err("v_short"));
        assert_eq!(judge(&speech(20.5, 0.4, 0.001), RATE, text), Err("v_long"));
        let loud: Vec<f32> = speech(5.0, 1.6, 0.001).iter().map(|v| v.clamp(-1.0, 1.0)).collect();
        assert_eq!(judge(&loud, RATE, text), Err("v_loud"));
        let mut click = vec![0.0; RATE * 5];
        click[9000..9100].fill(0.8);
        assert_eq!(judge(&click, RATE, text), Err("v_quiet"));
        assert_eq!(judge(&[], RATE, text), Err("v_quiet"));
    }

    #[test]
    fn a_backup_comes_back_and_a_wrong_file_changes_nothing() {
        let root = std::env::temp_dir().join(format!("lt-voice-{}", std::process::id()));
        let (mine, zip) = (root.join("MyVoice"), root.join("backup.zip"));
        std::fs::create_dir_all(&root).unwrap();
        keep(&mine, &speech(5.0, 0.4, 0.001), RATE, "en", 2, &reading("en")[2]).unwrap();
        std::fs::write(mine.join("state.pt"), "large").unwrap();
        let s = state_in(&mine, "en");
        assert!(s.lines[2] > 4.9 && s.lines[1] == 0.0 && (s.total - s.lines[2]).abs() < 0.01 && s.paused && !s.trained);
        assert_eq!(state_in(&mine, "he").total, s.total);
        export_from(&mine, &zip).unwrap();
        std::fs::remove_dir_all(&mine).unwrap();
        import_to(&mine, &zip).unwrap();
        assert!(mine.join("en-003.wav").exists() && !mine.join("state.pt").exists());
        std::fs::write(root.join("photo.jpg"), "x").unwrap();
        tar(&["-a".as_ref(), "-cf".as_ref(), zip.as_ref(), "-C".as_ref(), root.as_ref(), "photo.jpg".as_ref()]).unwrap();
        assert_eq!(import_to(&mine, &zip).unwrap_err().to_string(), "voice_backup");
        std::fs::write(&zip, "not a zip").unwrap();
        assert!(import_to(&mine, &zip).is_err() && mine.join("en-003.wav").exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn every_language_has_enough_to_read() {
        for lang in LANGS {
            assert!(reading(lang).len() >= 40 && crate::lang::target_code("local", lang).is_some(), "{lang}");
            assert!(reading(lang).iter().all(|l| (45..=110).contains(&l.chars().count())), "{lang}");
        }
        assert_eq!(file("../x", 0), "en-001.wav");
        assert_eq!(file("he", 0), "he-001.wav");
    }
}
