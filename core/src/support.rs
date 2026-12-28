//! What a user needs when something is wrong: is there a newer version, and a report of a fault
//! without keys, names, recordings or anything that was said.
use std::path::Path;

use anyhow::{anyhow, bail, Result};
use serde_json::{json, Value};

use crate::settings::Settings;
use crate::{check, local, settings, voice};

pub const RELEASES: &str = "https://github.com/EladWidawski/RustyTranslationNow/releases";
/// By the number of the repository: a name can change hands after an account is renamed.
const LATEST: &str = "https://api.github.com/repositories/1512967261/releases/latest";

/// Asks GitHub, only when the user presses the button. Nothing about the user is sent.
pub fn update() -> Result<Value> {
    let out = local::hidden(std::process::Command::new("curl").args(["-sSL", "--proto", "=https", "--max-time", "15",
        "-A", settings::NAME, "-H", "Accept: application/vnd.github+json", "-w", "\n%{http_code}", LATEST])).output()?;
    if !out.status.success() { bail!("network: {}", String::from_utf8_lossy(&out.stderr).trim()); }
    let text = String::from_utf8_lossy(&out.stdout);
    let (body, code) = text.rsplit_once('\n').ok_or_else(|| anyhow!("network"))?;
    answer(code, body)
}

/// "newer" | "current" | "none", with the version on GitHub.
fn answer(code: &str, body: &str) -> Result<Value> {
    match code {
        "404" => return Ok(json!({"state": "none"})),
        "200" => {}
        _ => bail!("network: GitHub {code}"),
    }
    let release: Value = serde_json::from_str(body)?;
    let tag = release["tag_name"].as_str().unwrap_or("").trim_start_matches('v').to_string();
    let theirs = numbers(&tag).ok_or_else(|| anyhow!("network: GitHub: {tag:?}"))?;
    let ours = numbers(env!("CARGO_PKG_VERSION")).unwrap();
    Ok(json!({"state": if theirs > ours { "newer" } else { "current" }, "version": tag}))
}

fn numbers(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.split('.').map(|p| p.parse().ok());
    let found = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(found)
}

/// Whether a dialog that chooses a file is on the screen now. Another file manager can take the place of the dialog
/// of Windows and show it from its own process, so any window that belongs to `main`, our main window, counts too.
#[cfg(windows)]
pub fn dialog_open(main: isize) -> bool {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetClassNameW, GetWindow, GetWindowThreadProcessId, IsWindowVisible, GW_OWNER};
    unsafe extern "system" fn each(window: HWND, search: LPARAM) -> i32 {
        let (main, found) = &mut *(search as *mut (isize, bool));
        if IsWindowVisible(window) == 0 { return 1; }
        let (mut process, mut class) = (0u32, [0u16; 16]);
        GetWindowThreadProcessId(window, &mut process);
        let size = GetClassNameW(window, class.as_mut_ptr(), class.len() as i32).max(0) as usize;
        let ours = process == std::process::id();
        *found = ours && String::from_utf16_lossy(&class[..size]) == "#32770"
            || !ours && *main != 0 && GetWindow(window, GW_OWNER) as isize == *main;
        !*found as i32
    }
    let mut search = (main, false);
    unsafe { EnumWindows(Some(each), &mut search as *mut (isize, bool) as LPARAM) };
    search.1
}

#[cfg(not(windows))]
pub fn dialog_open(_main: isize) -> bool {
    true
}

fn home() -> String {
    std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default()
}

/// A name in the user's downloads that is not taken, for when Windows shows no dialog.
pub fn free_name(name: &str) -> std::path::PathBuf {
    let downloads = std::path::PathBuf::from(home()).join("Downloads");
    free_name_in(&if downloads.is_dir() { downloads } else { settings::dir() }, name)
}

fn free_name_in(folder: &Path, name: &str) -> std::path::PathBuf {
    let (stem, end) = name.rsplit_once('.').unwrap_or((name, ""));
    (1..).map(|n| folder.join(if n == 1 { name.to_string() } else { format!("{stem} ({n}).{end}") })).find(|p| !p.exists()).unwrap()
}

/// Settings that explain a fault. Devices, profiles and the word list can hold names.
const SAFE: [&str; 21] = ["ui", "engine", "source", "target", "monitor", "monitor_volume", "output_volume", "original_mix", "gate_db",
    "denoise", "ptt", "echo", "clone_voice", "incoming", "overlay", "daily_limit", "local_fast", "local_voice", "spare_voice", "own_speaker", "hotkeys"];

pub fn report(s: &Settings) -> String {
    let have = |b: bool| if b { "yes" } else { "no" };
    let keys: Vec<String> = ["gemini", "openai", "palabra"].iter().map(|e| settings::key(e)).collect();
    let all = serde_json::to_value(s).unwrap_or_default();
    let mut text = format!("{} {}\nSystem: {} ({})\nPortable: {}\n", settings::NAME, env!("CARGO_PKG_VERSION"),
        sysinfo::System::long_os_version().unwrap_or_default(), std::env::consts::ARCH, have(settings::portable().is_some()));
    for i in check::local(&s.local_root()) { text += &format!("{}: {} {} {}\n", i.id, i.status, i.why, i.info); }
    text += &format!("Local engine installed: {}\nTrained voice: {}\n", have(local::installed(&s.local_root())), have(voice::trained().is_some()));
    text += &format!("Keys saved: Gemini {}, OpenAI {}, Palabra {}\n", have(!keys[0].is_empty()), have(!keys[1].is_empty()), have(!keys[2].is_empty()));
    text += &format!("Chosen by the user: microphone {}, output {}, headphones {}, voice recording {}\n",
        have(!s.mic.is_empty()), have(!s.virtual_out.is_empty()), have(!s.headphones.is_empty()), have(!s.voice_sample.is_empty()));
    for name in SAFE { text += &format!("{name}: {}\n", all[name]); }
    let log = |path: &Path, lines: usize| {
        let all = std::fs::read(path).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_else(|_| "(none)".into());
        let from = all.lines().count().saturating_sub(lines);
        all.lines().skip(from).collect::<Vec<_>>().join("\n")
    };
    text += &format!("\n--- app.log ---\n{}\n\n--- training.log ---\n{}\n", log(&settings::dir().join("app.log"), 400), log(&voice::folder().join("training.log"), 80));
    let private: Vec<String> = keys.into_iter().chain([s.mic.clone(), s.virtual_out.clone(), s.headphones.clone()]).collect();
    clean(&text, &private, &home()).replace('\n', "\r\n")
}

/// Without keys, the user's folder and name, and addresses.
fn clean(text: &str, private: &[String], home: &str) -> String {
    let mut text = text.to_string();
    for p in private.iter().filter(|p| p.len() > 3) { text = text.replace(p.as_str(), "[hidden]"); }
    if !home.is_empty() {
        // Paths come with one, two or four backslashes, or with slashes.
        let parts: Vec<String> = home.split(['\\', '/']).map(regex_lite::escape).collect();
        let path = regex_lite::Regex::new(&format!("(?i){}", parts.join(r"[\\/]+"))).unwrap();
        text = path.replace_all(&text, "[home]").into_owned();
        if let Some(name) = home.rsplit(['\\', '/']).next().filter(|n| n.len() > 2) {
            text = regex_lite::Regex::new(&format!(r"(?i)\b{}\b", regex_lite::escape(name))).unwrap().replace_all(&text, "[user]").into_owned();
        }
    }
    for pattern in [r"(?:AIza|AQ\.|sk-|hf_|gh[pousr]_)[\w.-]{6,}", r"(?i)\b(?:bearer|key=|token=)\s*[\w.-]{6,}", r"[\w.+-]+@[\w-]+\.[\w.]+", r"\b[A-Za-z0-9_-]{36,}\b"] {
        text = regex_lite::Regex::new(pattern).unwrap().replace_all(&text, "[hidden]").into_owned();
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_compared_as_numbers() {
        let ask = |tag: &str| answer("200", &json!({"tag_name": tag}).to_string()).unwrap()["state"].clone();
        assert_eq!(ask("v2.10.0"), "newer");
        assert_eq!(ask(concat!("v", env!("CARGO_PKG_VERSION"))), "current");
        assert_eq!(ask("v1.99.9"), "current");
        assert_eq!(answer("404", "").unwrap()["state"], "none");
        assert!(answer("403", "").is_err() && answer("200", r#"{"tag_name":"nightly"}"#).is_err() && answer("200", "<html>").is_err());
    }

    #[test]
    fn a_report_has_nothing_private() {
        let key = "zz11-my-own-key";
        let text = format!("a {key} b AIzaSyA1234567890 c AQ.Ab8RN6-x_yz d sk-proj-abcdef123 e Bearer abc.def.ghi f me@example.com \
            g C:\\Users\\dana\\AppData\\x h C:\\\\Users\\\\Dana\\\\x i c:/users/dana/x j dana's PC k AirPods of Dana l {}", "f".repeat(40));
        let out = clean(&text, &[key.into(), "AirPods of Dana".into(), String::new()], "C:\\Users\\dana");
        for bad in [key, "AIza", "AQ.", "sk-", "abc.def", "me@", "dana", "Dana", "AirPods", "ffff"] { assert!(!out.contains(bad), "{bad}: {out}"); }
        assert!(out.contains("g [home]\\AppData\\x"), "{out}");
        assert_eq!(clean("a /home/dana/x b dana", &[], "/home/dana"), "a [home]/x b [user]");
        let all = serde_json::to_value(Settings::default()).unwrap();
        for name in SAFE { assert!(all.get(name).is_some(), "{name}"); }
    }

    #[test]
    fn nothing_is_overwritten_without_a_question() {
        let folder = std::env::temp_dir().join(format!("lt-name-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        for expected in ["a.zip", "a (2).zip", "a (3).zip"] {
            let path = free_name_in(&folder, "a.zip");
            assert_eq!(path, folder.join(expected));
            std::fs::write(path, "").unwrap();
        }
        std::fs::remove_dir_all(&folder).unwrap();
        #[cfg(windows)]
        assert!(!dialog_open(0));
    }

    #[test]
    fn a_whole_report_can_be_made() {
        let s = Settings { mic: "AirPods of Dana".into(), profiles: [("Secret friend".to_string(), json!({}))].into(), ..Default::default() };
        let text = report(&s);
        assert!(text.contains("engine: ") && text.contains("microphone yes") && !text.contains("Dana") && !text.contains("Secret"));
    }
}
