//! Checks that this computer can run the app. Results are codes; the window has the words.
use std::path::Path;
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::audio::{self, Input, Output, Want};
use crate::dsp;
use crate::settings::Settings;
use crate::{engine, lang, local};

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Item {
    pub id: &'static str,
    /// ok | warn | fail, and in the full check also run | skip
    pub status: &'static str,
    /// Which sentence explains the result.
    pub why: String,
    /// A name, a size or the server's words.
    pub info: String,
    /// "app" is needed by everyone, "local" only by the local engine, "full" is the full check.
    pub scope: &'static str,
}

fn item(id: &'static str, status: &'static str, why: &str, info: impl Into<String>) -> Item {
    let local = matches!(id, "gpu" | "ram_local" | "disk");
    Item { id, status, why: why.into(), info: info.into(), scope: if local { "local" } else { "app" } }
}

pub fn windows_version(build: u32) -> Item {
    match build {
        0 => item("os", "fail", "not_windows", std::env::consts::OS),
        b if b < 17763 => item("os", "fail", "old", b.to_string()),
        b => item("os", "ok", "", format!("Windows {} ({b})", if b >= 22000 { 11 } else { 10 })),
    }
}

#[cfg(windows)]
fn system() -> Item {
    windows_version(build_number())
}

#[cfg(not(windows))]
fn system() -> Item {
    item("os", "ok", "", sysinfo::System::long_os_version().unwrap_or_else(|_| std::env::consts::OS.into()))
}

#[cfg(windows)]
fn build_number() -> u32 {
    use windows_sys::Win32::System::Registry::*;
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (mut data, mut size) = ([0u16; 32], 64u32);
    let result = unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, wide("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion").as_ptr(),
                     wide("CurrentBuildNumber").as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(),
                     data.as_mut_ptr().cast(), &mut size)
    };
    if result != 0 { return 0; }
    String::from_utf16_lossy(&data).trim_end_matches('\0').parse().unwrap_or(0)
}

/// Lines of `nvidia-smi --query-gpu=name,memory.total,driver_version`; the largest card counts.
pub fn gpu(text: &str) -> Item {
    let best = text.lines().filter_map(|l| {
        let p: Vec<&str> = l.split(',').map(str::trim).collect();
        Some((p.get(1)?.parse::<f32>().ok()? / 1024.0, p[0].to_string(), p.get(2)?.to_string()))
    }).max_by(|a, b| a.0.total_cmp(&b.0));
    let Some((gb, name, driver)) = best else { return item("gpu", "fail", "none", "") };
    let info = format!("{name}, {gb:.0} GB");
    let major: u32 = driver.split('.').next().and_then(|v| v.parse().ok()).unwrap_or(999);
    if gb < 7.5 {
        item("gpu", "fail", "small", info)
    } else if major < 528 {
        item("gpu", "fail", "driver", format!("{info}, {driver}"))
    } else if gb < 11.5 {
        item("gpu", "warn", "tight", info)
    } else {
        item("gpu", "ok", "", info)
    }
}

pub fn memory() -> f32 {
    let Ok(mut s) = sysinfo::System::new() else { return 0.0 };
    s.refresh_memory();
    s.total_memory() as f32 / (1u64 << 30) as f32
}

/// Free gigabytes on the disk that holds `path`, which does not have to exist yet.
pub fn free_space(path: &Path) -> f32 {
    let mut at = path;
    while !at.exists() {
        match at.parent() { Some(p) => at = p, None => return 0.0 }
    }
    free_bytes(at) as f32 / (1u64 << 30) as f32
}

#[cfg(windows)]
fn free_bytes(at: &Path) -> u64 {
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = at.as_os_str().encode_wide().chain([0]).collect();
    let mut free = 0u64;
    unsafe {
        windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(
            wide.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut());
    }
    free
}

#[cfg(not(windows))]
fn free_bytes(at: &Path) -> u64 {
    let Ok(at) = at.canonicalize() else { return 0 };
    let Ok(disks) = sysinfo::Disks::new_with_refreshed_list() else { return 0 };
    disks.iter().filter(|d| at.starts_with(d.mount_point())).max_by_key(|d| d.mount_point().as_os_str().len())
        .map_or(0, |d| d.available_space())
}

/// What the local engine needs from the hardware, for a given folder.
pub fn local(root: &Path) -> Vec<Item> {
    let mut query = std::process::Command::new("nvidia-smi");
    query.args(["--query-gpu=name,memory.total,driver_version", "--format=csv,noheader,nounits"]);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut query, 0x0800_0000);
    let text = query.output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let ram = memory();
    let disk = free_space(root);
    let enough = disk >= 25.0 || local::installed(root);
    vec![gpu(&text),
         item("ram_local", if ram >= 15.0 { "ok" } else { "fail" }, if ram >= 15.0 { "" } else { "small" }, format!("{ram:.0} GB")),
         item("disk", if enough { "ok" } else { "fail" }, if enough { "" } else { "small" }, format!("{disk:.0} GB"))]
}

fn microphone(name: &str) -> Item {
    let mut mic = match Input::open(Want::Named(name)) {
        Ok(m) => m,
        Err(e) if e.to_string() == "no_mic" => return item("mic", "fail", "none", ""),
        Err(e) => return item("mic", "fail", "blocked", e.to_string()),
    };
    std::thread::sleep(Duration::from_millis(600));
    let mut heard = vec![];
    mic.read(&mut heard);
    if heard.iter().all(|v| *v == 0.0) {
        return item("mic", "warn", "silent", mic.name);
    }
    item("mic", "ok", "", mic.name)
}

/// Plays a tone into the cable and listens on the side that Discord uses.
pub fn passes_through(play: Want, record: Want) -> Item {
    let run = || -> anyhow::Result<bool> {
        let (mut out, mut mic) = (Output::open(play)?, Input::open(record)?);
        let (mut at, mut heard) = (0usize, vec![]);
        let end = Instant::now() + Duration::from_millis(3500);
        while Instant::now() < end {
            while out.hungry() {
                let part: Vec<f32> = (0..out.rate / 100).map(|i| {
                    0.2 * (std::f32::consts::TAU * 440.0 * ((at + i) % out.rate) as f32 / out.rate as f32).sin()
                }).collect();
                at += part.len();
                out.write(&part);
            }
            mic.read(&mut heard);
            let n = mic.rate * 3 / 10;
            if heard.len() > n && dsp::tone_share(&heard[heard.len() - n..], mic.rate, 440.0) > 0.5 {
                return Ok(true);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        Ok(false)
    };
    match run() {
        Ok(true) => item("loop", "ok", "", ""),
        Ok(false) => item("loop", "fail", "silent", ""),
        Err(e) => item("loop", "fail", "error", e.to_string()),
    }
}

/// Takes a few seconds. Translation must be stopped, and `add` is called after each result.
pub fn run(s: &Settings, key: &str, runtime: &tokio::runtime::Handle, add: &dyn Fn(Item)) {
    add(system());
    crate::virtual_mic::prepare();
    add(microphone(&s.mic));
    let (ins, outs) = (audio::list(true), audio::list(false));
    if audio::cable_playback(&outs).is_some() && audio::cable_recording(&ins).is_some() {
        let name = audio::cable_recording(&ins).map(|i| ins[i].name.clone()).unwrap_or_default();
        add(item("cable", "ok", "", name));
        if outs.iter().any(|d| d.default && d.cable) {
            add(item("speaker", "warn", "cable", ""));
        }
        add(passes_through(Want::Cable, Want::Cable));
    } else {
        add(item("cable", "fail", "none", ""));
    }
    if s.engine != "local" {
        let why = if key.is_empty() { ("missing".to_string(), String::new()) } else {
            let target = if lang::target_code(&s.engine, &s.target).is_some() { s.target.clone() } else { "en".into() };
            crate::wait(runtime, engine::verify(engine::Cloud {
                engine: s.engine.clone(), key: key.into(), source: s.source.clone(), target,
                echo: s.echo, clone_voice: false, url: None }))
        };
        let status = match why.0.as_str() { "ok" => "ok", "quota" | "network" => "warn", _ => "fail" };
        add(item("key", status, if status == "ok" { "" } else { &why.0 }, why.1.chars().take(300).collect::<String>()));
    }
    for i in local(&s.local_root()) {
        add(i);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graphics_cards() {
        let status = |t: &str| { let i = gpu(t); (i.status, i.why) };
        assert_eq!(status(""), ("fail", "none".into()));
        assert_eq!(status("GT 710, 2048, 470.1\nRTX 4070, 12282, 560.94"), ("ok", "".into()));
        assert_eq!(status("RTX 3060 Ti, 8192, 560.1"), ("warn", "tight".into()));
        assert_eq!(status("GTX 1650, 4096, 560.1"), ("fail", "small".into()));
        assert_eq!(status("RTX 4070, 12282, 470.1"), ("fail", "driver".into()));
    }

    #[test]
    fn windows_builds() {
        assert_eq!(windows_version(22631).status, "ok");
        assert_eq!(windows_version(10240).why, "old");
        assert_eq!(windows_version(0).status, "fail");
    }

    #[test]
    fn this_computer_has_memory_and_disk() {
        assert!(memory() > 0.5);
        assert!(free_space(&std::env::temp_dir().join("does/not/exist")) > 0.0);
    }
}
