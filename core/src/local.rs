//! The optional local engine: installs into a folder the user chooses, and runs from there.
//! It is a separate program, so the app itself stays small and its memory is freed on stop.
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::{mpsc, watch};

use crate::engine::{Event, Mode, Sink};
use crate::settings::Settings;

const PORT: u16 = 11_535; // our own Ollama, apart from one the user may already have. Another is used when this is taken
const MODEL: &str = "translategemma:4b";
/// Adds Hebrew vowel marks, so that the voice reads Hebrew correctly. Name, address and checksum.
const MARKS: [(&str, &str, &str); 2] = [
    ("tokenizer.json", "https://huggingface.co/dicta-il/dictabert-large-char-menaked/resolve/main/tokenizer.json",
     "8e62e3b46c924e14fc32c749ef8944c311411ce9c4dc01c5b606953a169140ba"),
    ("dicta-1.0.onnx", "https://github.com/thewh1teagle/dicta-onnx/releases/download/model-files-v1.0/dicta-1.0.onnx",
     "b7ea5a8dbf4d2991d453480bb2666e66fb2bab7380323986cbbc447d6b7917db"),
];
/// A clearer voice, and the only one here that speaks Ukrainian. Its code is part of it, so every file has one exact
/// version and checksum.
const VOICES: [(&str, &str, &str); 9] = [
    ("config.json", "https://huggingface.co/Zyphra/ZONOS3-Mini-hf/resolve/e39d30df560125d9c434acd5cb0e83e4c2d64e0d/config.json",
     "8240d4ec52fa0403e1685c700df17e01d707888d962fcfa401edde0a62ac569b"),
    ("configuration_zonos3.py", "https://huggingface.co/Zyphra/ZONOS3-Mini-hf/resolve/e39d30df560125d9c434acd5cb0e83e4c2d64e0d/configuration_zonos3.py",
     "a2f068eee6e4d4b85afdc219f3e74511026f5d804e5fb5d67223a7add656c0b0"),
    ("modeling_zonos3.py", "https://huggingface.co/Zyphra/ZONOS3-Mini-hf/resolve/e39d30df560125d9c434acd5cb0e83e4c2d64e0d/modeling_zonos3.py",
     "ef938e3338d3d379ec62cbf3fb5d7d9f3eca5413eac4038d881b342e94c9f812"),
    ("tokenizer.json", "https://huggingface.co/Zyphra/ZONOS3-Mini-hf/resolve/e39d30df560125d9c434acd5cb0e83e4c2d64e0d/tokenizer.json",
     "065373b77939d79e27d86300c7c9112da8dcd7f36bd949fa658a7550ffdbfed0"),
    ("tokenizer_config.json", "https://huggingface.co/Zyphra/ZONOS3-Mini-hf/resolve/e39d30df560125d9c434acd5cb0e83e4c2d64e0d/tokenizer_config.json",
     "69bcf7601b2687e22a4f5519e32c5f89550f176fe69fb489f3d51b9a73b20411"),
    ("special_tokens_map.json", "https://huggingface.co/Zyphra/ZONOS3-Mini-hf/resolve/e39d30df560125d9c434acd5cb0e83e4c2d64e0d/special_tokens_map.json",
     "b500bca2c6aea722aed62e446af2a230c6a92c1d05f92a53a2a43f9a327b954b"),
    ("voices.json", "https://huggingface.co/Zyphra/ZONOS3-Mini-hf/resolve/e39d30df560125d9c434acd5cb0e83e4c2d64e0d/voices.json",
     "e38c9517b995a3ac952adaef462a18271cacd359448ed57d9a9a6ee22b1e8174"),
    ("voices.safetensors", "https://huggingface.co/Zyphra/ZONOS3-Mini-hf/resolve/e39d30df560125d9c434acd5cb0e83e4c2d64e0d/voices.safetensors",
     "da2377fb4c530dda80ae7aba71be99f032fa33377b447cbac706e376ce972c0b"),
    ("model.safetensors", "https://huggingface.co/Zyphra/ZONOS3-Mini-hf/resolve/e39d30df560125d9c434acd5cb0e83e4c2d64e0d/model.safetensors",
     "2d84a7b35c8e8bd4e962de84616285cf46ced398df016d7391f8cd2324985cb3"),
];
const VERSION: u32 = 1;
const MARKER: &str = "livetranslate-engine.json";
const FILES: [(&str, &str); 3] = [
    ("worker.py", include_str!("../../local_engine/worker.py")),
    ("requirements.txt", include_str!("../../local_engine/requirements.txt")),
    ("overrides.txt", include_str!("../../local_engine/overrides.txt")),
];

/// Hebrew first names and surnames with their English spelling. The worker reads it from its own folder.
const HEBREW_NAMES: &str = include_str!("../../local_engine/names.tsv");

/// Voices of nobody: computer made, see THIRD_PARTY.md.
pub fn built_in(voice: &str) -> &'static [u8] {
    if voice == "woman" { include_bytes!("../voices/woman.wav") } else { include_bytes!("../voices/man.wav") }
}

pub fn installed(root: &Path) -> bool {
    std::fs::read_to_string(root.join(MARKER)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .is_some_and(|v| v["version"] == VERSION && v["ready"] == true) && python(root).exists()
}

fn marks_folder(root: &Path) -> PathBuf {
    root.join("models/marks")
}

fn voices_folder(root: &Path) -> PathBuf {
    root.join("models/voices")
}

pub fn marks_ready(root: &Path) -> bool {
    MARKS.iter().all(|(name, ..)| marks_folder(root).join(name).exists())
}

pub fn voices_ready(root: &Path) -> bool {
    VOICES.iter().all(|(name, ..)| voices_folder(root).join(name).exists())
}

pub fn install_marks(root: &Path, progress: &(dyn Fn(&str) + Sync), cancel: &AtomicBool) -> Result<()> {
    install_files(root, marks_folder(root), &MARKS, progress, cancel)
}

pub fn install_voices(root: &Path, progress: &(dyn Fn(&str) + Sync), cancel: &AtomicBool) -> Result<()> {
    install_files(root, voices_folder(root), &VOICES, progress, cancel)
}

/// A file gets its final name only when it is whole and its checksum fits.
fn install_files(root: &Path, folder: PathBuf, files: &[(&str, &str, &str)], progress: &(dyn Fn(&str) + Sync), cancel: &AtomicBool) -> Result<()> {
    if !root.join(MARKER).exists() { bail!("local_missing"); }
    std::fs::create_dir_all(&folder)?;
    for &(name, url, sum) in files {
        let (file, part) = (folder.join(name), folder.join(format!("{name}.part")));
        if file.exists() { continue; }
        let done = download(url, &part, cancel, progress).and_then(|_| {
            if hash(&part)? != sum { bail!("{name}: the download is damaged (checksum mismatch)"); }
            Ok(std::fs::rename(&part, &file)?)
        });
        if done.is_err() { let _ = std::fs::remove_file(&part); }
        done?;
    }
    Ok(())
}

fn python(root: &Path) -> PathBuf {
    root.join(if cfg!(windows) { "env/Scripts/python.exe" } else { "env/bin/python" })
}

fn uv(root: &Path) -> PathBuf {
    root.join(if cfg!(windows) { "tools/uv.exe" } else { "tools/uv" })
}

fn ollama(root: &Path) -> PathBuf {
    root.join(if cfg!(windows) { "ollama/ollama.exe" } else { "ollama/bin/ollama" })
}

pub(crate) fn hidden(command: &mut std::process::Command) -> &mut std::process::Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // no console window
    }
    command
}

/// Everything that the engine downloads stays in its own folder.
fn environment(root: &Path, port: u16) -> Vec<(&'static str, String)> {
    let at = |p: &str| root.join(p).to_string_lossy().into_owned();
    let mut all = vec![("UV_CACHE_DIR", at("cache/uv")), ("UV_PYTHON_INSTALL_DIR", at("python")),
         ("UV_PYTHON_PREFERENCE", "only-managed".into()), ("UV_NO_PROGRESS", "1".into()),
         ("HF_HOME", at("models/speech")), ("HF_HUB_DISABLE_TELEMETRY", "1".into()),
         ("OLLAMA_MODELS", at("models/translation")), ("OLLAMA_HOST", format!("127.0.0.1:{port}")),
         ("LIVETRANSLATE_OLLAMA", format!("http://127.0.0.1:{port}")), ("LIVETRANSLATE_MARKS", marks_folder(root).to_string_lossy().into_owned()),
         ("LIVETRANSLATE_VOICES", if voices_ready(root) { voices_folder(root).to_string_lossy().into_owned() } else { String::new() }),
         ("PYTHONUTF8", "1".into()), ("PYTHONIOENCODING", "utf-8".into())];
    if cfg!(target_os = "linux") { // where PyTorch brings the parts of CUDA that Whisper needs
        let parts = ["cublas", "cudnn"].map(|p| at(&format!("env/lib/python3.11/site-packages/nvidia/{p}/lib")));
        let before = std::env::var("LD_LIBRARY_PATH").unwrap_or_default();
        all.push(("LD_LIBRARY_PATH", parts.into_iter().chain([before]).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(":")));
    }
    all
}

/// Ends the program when dropped, and when the app itself crashes.
pub struct Child(std::process::Child);

impl Child {
    fn start(command: &mut std::process::Command) -> Result<Self> {
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(command, 0); // so that it ends together with its own programs
        let child = hidden(command).spawn()?;
        #[cfg(windows)]
        tie(std::os::windows::io::AsRawHandle::as_raw_handle(&child));
        Ok(Self(child))
    }
}

/// Ends a program and those that it started.
fn end(id: u32) {
    let mut command = std::process::Command::new(if cfg!(windows) { "taskkill" } else { "kill" });
    if cfg!(windows) { command.args(["/T", "/F", "/PID", &id.to_string()]); } else { command.args(["-KILL", "--", &format!("-{id}")]); }
    let _ = hidden(command.stdout(Stdio::null()).stderr(Stdio::null())).status();
}

impl Drop for Child {
    fn drop(&mut self) {
        end(self.0.id());
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[cfg(windows)]
fn tie(process: std::os::windows::io::RawHandle) {
    use windows_sys::Win32::System::JobObjects::*;
    static JOB: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    unsafe {
        let job = *JOB.get_or_init(|| {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(job, JobObjectExtendedLimitInformation, &info as *const _ as *const _,
                                    std::mem::size_of_val(&info) as u32);
            job as usize
        });
        AssignProcessToJobObject(job as _, process as _);
    }
}

/// `wanted` when it is free, or becomes free soon: after a restart the previous engine may
/// still be closing. Otherwise any free port.
fn free_port(wanted: u16, patience: Duration) -> Result<u16> {
    let until = std::time::Instant::now() + patience;
    loop {
        if std::net::TcpListener::bind(("127.0.0.1", wanted)).is_ok() {
            return Ok(wanted);
        }
        if std::time::Instant::now() >= until {
            let port = std::net::TcpListener::bind(("127.0.0.1", 0))?.local_addr()?.port();
            log::warn!("port {wanted} is in use, taking {port}");
            return Ok(port);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn start_ollama(root: &Path) -> Result<(Child, u16)> {
    let port = free_port(PORT, Duration::from_secs(3))?;
    let port_open = || std::net::TcpStream::connect_timeout(
        &([127, 0, 0, 1], port).into(), Duration::from_millis(300)).is_ok();
    let mut child = Child::start(std::process::Command::new(ollama(root)).arg("serve")
        .envs(environment(root, port)).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()))?;
    for _ in 0..100 {
        std::thread::sleep(Duration::from_millis(200));
        if port_open() {
            return Ok((child, port));
        }
        if let Some(status) = child.0.try_wait()? {
            bail!("ollama ended: {status}");
        }
    }
    bail!("ollama did not start")
}

// ---- installation ------------------------------------------------------------------------

pub type Progress<'a> = &'a (dyn Fn(u8, &str) + Sync);

fn step(cancel: &AtomicBool) -> Result<()> {
    if cancel.load(Relaxed) { bail!("cancelled") } else { Ok(()) }
}

/// Runs a program and passes on its output, line by line.
fn run_tool(command: &mut std::process::Command, line: &(dyn Fn(&str) + Sync), cancel: &AtomicBool) -> Result<()> {
    let mut child = Child::start(command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()))?;
    let (out, err) = (child.0.stdout.take().unwrap(), child.0.stderr.take().unwrap());
    let last = std::sync::Mutex::new(String::new());
    let read = |mut source: Box<dyn Read + Send>| {
        let (mut pending, mut chunk) = (vec![], [0u8; 4096]);
        while let Ok(n) = source.read(&mut chunk) {
            if n == 0 { break; }
            pending.extend_from_slice(&chunk[..n]);
            while let Some(at) = pending.iter().position(|b| *b == b'\n' || *b == b'\r') {
                let text = plain(&String::from_utf8_lossy(&pending[..at]));
                pending.drain(..=at);
                if !text.is_empty() {
                    line(&text);
                    *last.lock().unwrap() = text;
                }
            }
        }
    };
    let status = std::thread::scope(|s| {
        s.spawn(|| read(Box::new(out)));
        s.spawn(|| read(Box::new(err)));
        loop {
            if let Some(status) = child.0.try_wait()? {
                return Ok::<_, anyhow::Error>(status);
            }
            if cancel.load(Relaxed) {
                end(child.0.id());
                let _ = child.0.kill();
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    })?;
    step(cancel)?;
    if !status.success() {
        bail!("{} ({status})", last.lock().unwrap());
    }
    Ok(())
}

/// Removes terminal colours and cursor movements.
fn plain(text: &str) -> String {
    let re = regex_lite::Regex::new(r"\x1b\[[0-9;?]*[A-Za-z]").unwrap();
    re.replace_all(text, "").trim().to_string()
}

/// Windows has curl and tar built in since version 1803.
fn download(url: &str, to: &Path, cancel: &AtomicBool, line: &(dyn Fn(&str) + Sync)) -> Result<()> {
    let finished = AtomicBool::new(false);
    std::thread::scope(|s| {
        s.spawn(|| while !finished.load(Relaxed) {
            std::thread::sleep(Duration::from_millis(700));
            if let Ok(m) = std::fs::metadata(to) { line(&format!("{} MB", m.len() >> 20)); }
        });
        let result = run_tool(std::process::Command::new("curl").args(["-fsSL", "--retry", "3", "--proto", "=https", "-o"])
            .arg(to).arg(url), &|t| line(t), cancel);
        finished.store(true, Relaxed);
        result
    }).with_context(|| format!("download {url}"))
}

fn hash(path: &Path) -> Result<String> {
    let mut file = std::fs::File::open(path)?;
    let (mut sha, mut chunk) = (Sha256::new(), vec![0u8; 1 << 20]);
    loop {
        let n = file.read(&mut chunk)?;
        if n == 0 { break; }
        sha.update(&chunk[..n]);
    }
    Ok(sha.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Finds the checksum of `name` in a list such as "abc123  ./name".
fn listed(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|l| {
        let mut words = l.split_whitespace();
        let sum = words.next()?;
        let file = words.next().unwrap_or(name).trim_start_matches(['*', '.', '/']);
        (file == name && sum.len() == 64).then(|| sum.to_lowercase())
    })
}

fn fetch_archive(root: &Path, base: &str, name: &str, sums: &str, to: &str, cancel: &AtomicBool,
                 line: &(dyn Fn(&str) + Sync)) -> Result<()> {
    let (archive, list) = (root.join(name), root.join("checksum.txt"));
    download(&format!("{base}/{sums}"), &list, cancel, &|_| {})?;
    let expected = listed(&std::fs::read_to_string(&list)?, name).ok_or_else(|| anyhow!("no checksum for {name}"))?;
    download(&format!("{base}/{name}"), &archive, cancel, line)?;
    if hash(&archive)? != expected {
        let _ = std::fs::remove_file(&archive);
        bail!("{name}: the download is damaged (checksum mismatch)");
    }
    let folder = root.join(to);
    std::fs::create_dir_all(&folder)?;
    let mut tar = std::process::Command::new("tar");
    tar.arg("-xf").arg(&archive).arg("-C").arg(&folder);
    if name.ends_with(".tar.gz") { tar.arg("--strip-components=1"); } // uv for Linux is inside one more folder
    run_tool(&mut tar, line, cancel)?;
    let _ = std::fs::remove_file(archive);
    let _ = std::fs::remove_file(list);
    Ok(())
}

const UV: &str = if cfg!(windows) { "uv-x86_64-pc-windows-msvc.zip" } else { "uv-x86_64-unknown-linux-gnu.tar.gz" };
const OLLAMA: &str = if cfg!(windows) { "ollama-windows-amd64.zip" } else { "ollama-linux-amd64.tar.zst" };

pub fn install(root: &Path, progress: Progress, cancel: &AtomicBool) -> Result<()> {
    std::fs::create_dir_all(root).context("folder")?;
    let used = std::fs::read_dir(root)?.next().is_some();
    if used && !root.join(MARKER).exists() {
        bail!("not_empty"); // never mix with the user's files, because removal deletes the folder
    }
    std::fs::write(root.join(MARKER), json!({"version": VERSION, "ready": false}).to_string())?;
    for (name, text) in FILES {
        std::fs::write(root.join(name), text)?;
    }
    let uv = uv(root);
    if !uv.exists() {
        progress(2, "uv");
        fetch_archive(root, "https://github.com/astral-sh/uv/releases/latest/download", UV,
                      &format!("{UV}.sha256"), "tools", cancel, &|t| progress(2, t))?;
    }
    if !ollama(root).exists() {
        progress(5, "Ollama");
        fetch_archive(root, "https://github.com/ollama/ollama/releases/latest/download", OLLAMA,
                      "sha256sum.txt", "ollama", cancel, &|t| progress(8, t))?;
    }
    let tool = || { let mut c = std::process::Command::new(&uv); c.envs(environment(root, PORT)).current_dir(root); c };
    progress(22, "Python 3.11");
    run_tool(tool().args(["venv", "--clear", "--python", "3.11", "env"]), &|t| progress(24, t), cancel)?;
    progress(28, "PyTorch");
    run_tool(tool().args(["pip", "install", "--python"]).arg(python(root)).args([
        "--index-strategy", "unsafe-best-match", "--extra-index-url", "https://download.pytorch.org/whl/cu128",
        "-r", "requirements.txt", "--override", "overrides.txt"]), &|t| progress(40, t), cancel)?;
    progress(60, MODEL);
    let (server, port) = start_ollama(root)?;
    run_tool(std::process::Command::new(ollama(root)).args(["pull", MODEL])
        .envs(environment(root, port)), &|t| progress(70, t), cancel)?;
    progress(76, "Dicta");
    install_marks(root, &|t| progress(78, t), cancel)?;
    progress(79, "ZONOS3-Mini");
    install_voices(root, &|t| progress(79, t), cancel)?;
    progress(80, "Whisper, Chatterbox");
    run_tool(std::process::Command::new(python(root)).args(["-u", "worker.py", "--self-test"])
        .envs(environment(root, port)).current_dir(root), &|t| progress(90, t), cancel)?;
    drop(server);
    let _ = std::fs::remove_dir_all(root.join("cache"));
    std::fs::write(root.join(MARKER), json!({"version": VERSION, "ready": true}).to_string())?;
    progress(100, "OK");
    Ok(())
}

/// Deletes only a folder that this app created.
pub fn remove(root: &Path) -> Result<()> {
    if !root.join(MARKER).exists() {
        bail!("not an engine folder");
    }
    Ok(std::fs::remove_dir_all(root)?)
}

// ---- running -----------------------------------------------------------------------------

pub async fn run(s: Settings, audio: mpsc::Receiver<Vec<i16>>, mut stop: watch::Receiver<bool>, sink: Sink) {
    sink(Event::Connecting);
    let root = s.local_root();
    if !installed(&root) {
        sink(Event::Failed("local_missing".into(), String::new()));
        return;
    }
    if s.target == "uk" && !voices_ready(&root) {
        sink(Event::Failed("local_voices".into(), String::new()));
        return;
    }
    let folder = root.clone();
    let server = tokio::task::spawn_blocking(move || start_ollama(&folder)).await;
    let (_server, port) = match server {
        Ok(Ok(started)) => started,
        Ok(Err(e)) => return sink(Event::Failed("local".into(), e.to_string())),
        Err(e) => return sink(Event::Failed("local".into(), e.to_string())),
    };
    if *stop.borrow() {
        return;
    }
    let command = match worker(&root, &s, port) {
        Ok(command) => command,
        Err(e) => return sink(Event::Failed("local".into(), format!("{e:#}"))),
    };
    let result = talk(command, &s, Feed::Audio(audio), &mut stop, &sink, &root.join("worker.log")).await;
    if let Err(e) = result {
        sink(Event::Failed("local".into(), e.to_string()));
    }
}

fn spare_file() -> PathBuf {
    crate::settings::dir().join("built-in-voice.wav")
}

/// Always the worker of this version, also with an engine that an older version installed.
fn worker(root: &Path, s: &Settings, port: u16) -> Result<std::process::Command> {
    let worker = crate::settings::dir().join("worker.py");
    for (path, data) in [(&worker, FILES[0].1.as_bytes()), (&worker.with_file_name("names.tsv"), HEBREW_NAMES.as_bytes()), (&spare_file(), built_in(s.built_in_voice()))] {
        std::fs::write(path, data).with_context(|| path.display().to_string())?;
    }
    let mut command = std::process::Command::new(python(root));
    command.arg("-u").arg(&worker).envs(environment(root, port)).current_dir(root);
    Ok(command)
}

/// Only the voice: speaks the texts that a cloud engine translated.
pub async fn speak(s: Settings, texts: mpsc::UnboundedReceiver<String>, mut stop: watch::Receiver<bool>, sink: Sink) -> Result<()> {
    let root = s.local_root();
    talk(worker(&root, &s, PORT)?, &s, Feed::Text(texts), &mut stop, &sink, &root.join("worker.log")).await
}

/// Trains on the recordings in `folder`. `watch` is called several times a second.
pub fn train(root: &Path, folder: &Path, progress: &dyn Fn(Value), watch: &dyn Fn()) -> Result<()> {
    use std::io::BufRead;
    let home = crate::settings::dir();
    std::fs::write(home.join("worker.py"), FILES[0].1)?;
    std::fs::write(home.join("trainer.py"), include_str!("../../local_engine/trainer.py"))?;
    let log = folder.join("training.log");
    let mut child = Child::start(std::process::Command::new(python(root)).arg("-u").arg(home.join("trainer.py")).arg(folder)
        .envs(environment(root, PORT)).env("PYTHONDONTWRITEBYTECODE", "1").current_dir(root)
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(std::fs::File::create(&log)?))?;
    let (tell, told) = std::sync::mpsc::channel();
    let out = child.0.stdout.take().unwrap();
    std::thread::spawn(move || for line in std::io::BufReader::new(out).lines().map_while(|l| l.ok()) {
        if tell.send(line).is_err() { break; }
    });
    loop {
        watch();
        match told.recv_timeout(Duration::from_millis(200)) {
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(_) => bail!("train: {}. {}", child.0.wait()?, log.display()), // ended without a word
            Ok(line) => {
                let Ok(m) = serde_json::from_str::<Value>(&line) else { continue };
                match m["t"].as_str() {
                    Some("progress") => {}
                    // What was heard does not belong in a log.
                    Some("skipped") => log::info!("training: {} does not match its text", m["file"]),
                    _ => log::info!("training: {m}"),
                }
                match m["t"].as_str().unwrap_or("") {
                    "error" => {
                        let (code, text) = (m["code"].as_str().unwrap_or("train"), m["text"].as_str().unwrap_or(""));
                        bail!("{}", if text.is_empty() { code.to_string() } else { format!("{code}: {text}") });
                    }
                    "done" | "stopped" => { progress(m); let _ = child.0.wait(); return Ok(()); }
                    _ => progress(m),
                }
            }
        }
    }
}

/// What the worker gets.
pub enum Feed {
    Audio(mpsc::Receiver<Vec<i16>>),
    Text(mpsc::UnboundedReceiver<String>),
}

impl Feed {
    async fn line(&mut self) -> Option<String> {
        match self {
            Feed::Audio(audio) => audio.recv().await.map(|pcm| {
                let bytes: Vec<u8> = pcm.iter().flat_map(|v| v.to_le_bytes()).collect();
                format!("{{\"t\":\"audio\",\"d\":\"{}\"}}\n", B64.encode(bytes))
            }),
            Feed::Text(texts) => texts.recv().await.map(|text| format!("{}\n", json!({"t": "say", "text": text}))),
        }
    }
}

pub async fn talk(mut command: std::process::Command, s: &Settings, mut feed: Feed,
                  stop: &mut watch::Receiver<bool>, sink: &Sink, log: &Path) -> Result<()> {
    hidden(&mut command);
    let mut child = tokio::process::Command::from(command).stdin(Stdio::piped()).stdout(Stdio::piped())
        .stderr(std::fs::File::create(log)?).kill_on_drop(true).spawn()?;
    #[cfg(windows)]
    if let Some(h) = child.raw_handle() { tie(h); }
    let mut input = child.stdin.take().unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let config = json!({"t": "config", "source": s.source, "target": s.target, "voice": s.own_voice(), "built_in": s.built_in_voice(), "trained": s.trained_voice(), "spare": spare_file(), "say": matches!(feed, Feed::Text(_)), "fast": s.local_fast, "glossary": s.glossary});
    input.write_all(format!("{config}\n").as_bytes()).await?;
    let mut ready = false;
    loop {
        tokio::select! {
            _ = stop.changed() => { let _ = child.kill().await; return Ok(()); }
            line = feed.line() => match line {
                None => { let _ = child.kill().await; return Ok(()); }
                Some(line) if ready => if input.write_all(line.as_bytes()).await.is_err() { ready = false; },
                Some(_) => {}
            },
            line = lines.next_line() => {
                let Some(line) = line? else {
                    let status = child.wait().await?;
                    bail!("{status}. {}", log.display());
                };
                let Ok(m) = serde_json::from_str::<Value>(&line) else { continue };
                let words = || format!("{} ", m["text"].as_str().unwrap_or(""));
                match m["t"].as_str().unwrap_or("") {
                    "ready" => { ready = true; sink(Event::Ready); }
                    "source" => sink(Event::Text { target: false, text: words(), mode: Mode::Append }),
                    "target" => sink(Event::Text { target: true, text: words(), mode: Mode::Append }),
                    "audio" => {
                        let bytes = B64.decode(m["d"].as_str().unwrap_or(""))?;
                        let pcm = bytes.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
                        sink(Event::Audio(pcm, m["sr"].as_u64().unwrap_or(24_000) as usize));
                    }
                    "steps" => {
                        let steps = ["pause", "listen", "translate", "voice", "total"].map(|k| m[k].as_f64().unwrap_or(0.0) as f32);
                        let [pause, listen, translate, voice, total] = steps;
                        log::info!("local engine: pause {pause:.2} + listening {listen:.2} + translation {translate:.2} + voice {voice:.2} = {total:.2} s");
                        sink(Event::Steps(steps));
                    }
                    "notice" => sink(Event::Notice(m["text"].as_str().unwrap_or("").into())),
                    "error" => bail!("{}", m["text"].as_str().unwrap_or("")),
                    _ => {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksums_and_terminal_text() {
        let sum = "a".repeat(64);
        assert_eq!(listed(&format!("{sum}  ./x.zip\n"), "x.zip"), Some(sum.clone()));
        assert_eq!(listed(&format!("{sum} *y.zip"), "x.zip"), None);
        assert_eq!(listed(&sum, "x.zip"), Some(sum));
        assert_eq!(plain("\x1b[?25lpulling 5%\x1b[K"), "pulling 5%");
    }

    #[test]
    fn who_speaks() {
        let mut s = Settings { voice_sample: "me.wav".into(), ..Default::default() };
        assert_eq!((s.own_voice(), s.built_in_voice()), ("me.wav", "man"));
        s.spare_voice = "woman".into();
        assert_eq!(s.built_in_voice(), "woman");
        s.local_voice = "man".into();
        assert_eq!((s.own_voice(), s.built_in_voice()), ("", "man"));
        assert!(built_in("man") != built_in("woman") && ["man", "woman"].iter().all(|v| built_in(v).starts_with(b"RIFF")));
    }

    #[test]
    fn a_taken_port_does_not_stop_the_engine() {
        let other = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let taken = other.local_addr().unwrap().port();
        let port = free_port(taken, Duration::ZERO).unwrap();
        assert_ne!(port, taken);
        assert!(environment(Path::new("x"), port).iter().any(|(k, v)| *k == "LIVETRANSLATE_OLLAMA" && v.ends_with(&port.to_string())));
        // The previous engine closes a moment later: its port is used again.
        let closing = std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(250)); drop(other); });
        assert_eq!(free_port(taken, Duration::from_secs(3)).unwrap(), taken);
        closing.join().unwrap();
    }

    #[test]
    fn never_touches_a_folder_with_other_files() {
        let root = std::env::temp_dir().join(format!("lt-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("photo.jpg"), "x").unwrap();
        let e = install(&root, &|_, _| {}, &AtomicBool::new(false)).unwrap_err();
        assert_eq!(e.to_string(), "not_empty");
        assert!(remove(&root).is_err() && root.join("photo.jpg").exists());
        // Nor does the part that reads Hebrew, which counts only when both of its files are there.
        assert_eq!(install_marks(&root, &|_| {}, &AtomicBool::new(false)).unwrap_err().to_string(), "local_missing");
        std::fs::create_dir_all(marks_folder(&root)).unwrap();
        std::fs::write(marks_folder(&root).join(MARKS[0].0), "x").unwrap();
        assert!(!marks_ready(&root) && !voices_ready(&root) && MARKS.iter().chain(&VOICES).all(|m| m.2.len() == 64));
        assert!(VOICES.iter().all(|v| v.1.contains("/resolve/e39d30df5601")), "one exact version, never the newest");
        std::fs::remove_dir_all(&root).unwrap();
    }
}
