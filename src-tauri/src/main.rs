#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(non_snake_case)] // the program file has the name of the app
//! The window, the tray icon and the commands the window can call.
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

use lt_core::engine::{self, Cloud};
use lt_core::pipeline::{self, Out, Pipeline, Shared};
use lt_core::settings::{self, Settings};
use lt_core::transcript::Transcript;
use lt_core::{audio, check, fulltest, hotkeys, lang, local, rename, support, voice};
use serde_json::{json, Value};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

/// For faults on any thread.
static WINDOW: std::sync::OnceLock<AppHandle> = std::sync::OnceLock::new();

struct App {
    shared: Arc<Shared>,
    pipeline: Mutex<Option<Pipeline>>,
    transcript: Mutex<Transcript>,
    status: Mutex<&'static str>,
    keys: hotkeys::Bindings,
    runtime: tokio::runtime::Runtime,
    /// A check or a recording is using the microphone.
    busy: AtomicBool,
    installing: AtomicBool,
    cancel: AtomicBool,
}

type Answer<T> = Result<T, String>;

fn words(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn tell(app: &AppHandle, kind: &str, data: Value) {
    let _ = app.emit("lt", json!({"kind": kind, "data": data}));
}

fn set_status(app: &AppHandle, status: &'static str) {
    let state: State<App> = app.state();
    if !matches!(status, "device_lost" | "device_back") {
        *state.status.lock().unwrap() = status;
    }
    tell(app, "status", json!(status));
}

fn running(app: &AppHandle) -> bool {
    app.state::<App>().pipeline.lock().unwrap().is_some()
}

// ---- settings ----------------------------------------------------------------------------

#[tauri::command]
fn load(state: State<App>) -> Value {
    let s = state.shared.settings.read().unwrap().clone();
    let langs: Vec<Value> = lang::LANGS.iter().map(|l| {
        let mut v = serde_json::to_value(l).unwrap();
        v["engines"] = json!(lang::ENGINES.iter().filter(|e| lang::target_code(e, l.code).is_some()).collect::<Vec<_>>());
        v
    }).collect();
    json!({
        "langs": langs,
        "keys": keys(),
        "running": state.pipeline.lock().unwrap().is_some(),
        "status": *state.status.lock().unwrap(),
        "mode": state.shared.mode.load(Relaxed),
        "lines": state.transcript.lock().unwrap().lines,
        "installed": local::installed(&s.local_root()),
        "marks": local::marks_ready(&s.local_root()),
        "voices": local::voices_ready(&s.local_root()),
        "installing": state.installing.load(Relaxed),
        "local_root": s.local_root(),
        "portable": settings::portable().is_some(),
        "trained": voice::trained().is_some(),
        "version": env!("CARGO_PKG_VERSION"),
        "os": std::env::consts::OS,
        "settings": s,
    })
}

/// Which engines have a key. The keys themselves never go back to the window.
fn keys() -> Value {
    json!({"gemini": !settings::key("gemini").is_empty(), "openai": !settings::key("openai").is_empty(),
           "palabra": !settings::key("palabra").is_empty()})
}

#[tauri::command(async)]
fn change(app: AppHandle, state: State<App>, patch: Value) -> Answer<Settings> {
    let before = state.shared.settings.read().unwrap().clone();
    let mut now = before.merged(&patch);
    if lang::target_code(&now.engine, &now.target).is_none() {
        now.target = if now.source == "en" { "es".into() } else { "en".into() };
    }
    if now.target != before.target {
        now.recent.retain(|c| *c != before.target && *c != now.target);
        now.recent.insert(0, before.target.clone());
        now.recent.truncate(5);
    }
    *state.shared.settings.write().unwrap() = now.clone();
    *state.keys.lock().unwrap() = now.hotkeys.clone();
    now.save().map_err(words)?;
    if let Some(p) = &*state.pipeline.lock().unwrap() {
        let engine = |s: &Settings| (s.engine.clone(), s.source.clone(), s.target.clone(), s.echo, s.clone_voice,
                                     s.glossary.clone(), s.voice_sample.clone(), s.local_fast,
                                     s.local_voice.clone(), s.spare_voice.clone(), s.own_speaker);
        let devices = |s: &Settings| (s.mic.clone(), s.virtual_out.clone(), s.headphones.clone(), s.monitor, s.incoming);
        if devices(&before) != devices(&now) {
            p.reopen_devices();
        }
        if engine(&before) != engine(&now) {
            p.restart_engine();
        }
    }
    if before.ui != now.ui {
        if let (Some(tray), Ok(menu)) = (app.tray_by_id("main"), tray_menu(&app, &now.ui)) {
            let _ = tray.set_menu(Some(menu));
        }
    }
    if before.overlay != now.overlay {
        show_overlay(&app, now.overlay);
    }
    tell(&app, "settings", json!(now));
    Ok(now)
}

#[tauri::command(async)]
fn save_key(app: AppHandle, state: State<App>, engine: String, key: String) -> Answer<Value> {
    if !["gemini", "openai", "palabra"].contains(&engine.as_str()) {
        return Err("engine".into());
    }
    if key.trim().is_empty() {
        settings::set_key(&engine, "").map_err(words)?;
        tell(&app, "keys", keys());
        return Ok(json!({"result": "removed"}));
    }
    if engine::looks_cut(&key) {
        return Ok(json!({"result": "cut"}));
    }
    let key = engine::clean_key(&key);
    let s = state.shared.settings.read().unwrap().clone();
    let target = if lang::target_code(&engine, &s.target).is_some() { s.target } else { "en".into() };
    let (result, detail) = lt_core::wait(state.runtime.handle(), engine::verify(Cloud {
        engine: engine.clone(), key: key.clone(), source: s.source, target, echo: true, clone_voice: false, url: None }));
    // A key that could not be checked now (no network, quota used up) may still be right.
    if matches!(result.as_str(), "ok" | "network" | "quota") {
        settings::set_key(&engine, &key).map_err(words)?;
    }
    tell(&app, "keys", keys());
    Ok(json!({"result": result, "detail": detail}))
}

#[tauri::command(async)]
fn devices() -> Value {
    let inputs = audio::list(true);
    let microphone = audio::cable_recording(&inputs).map(|i| inputs[i].name.clone());
    json!({"inputs": inputs, "outputs": audio::list(false), "virtual_mic": microphone, "renamed": rename::renamed()})
}

#[tauri::command]
fn levels(state: State<App>) -> (f32, f32, f32) {
    state.shared.levels()
}

#[tauri::command]
fn usage(state: State<App>) -> Value {
    let u = state.shared.usage.lock().unwrap();
    let engine = state.shared.settings.read().unwrap().engine.clone();
    let minutes = u.of(&engine) / 60.0;
    json!({"minutes": minutes, "dollars": settings::price(&engine).map(|p| p * minutes)})
}

// ---- running -----------------------------------------------------------------------------

fn notify(app: AppHandle) -> pipeline::Notify {
    Arc::new(move |out| match out {
        Out::Status(s) => set_status(&app, s),
        Out::Text { kind, text, mode } => {
            let line = app.state::<App>().transcript.lock().unwrap().add(kind, &text, mode);
            tell(&app, "line", json!(line));
        }
        Out::Latency(t) => tell(&app, "latency", json!(t)),
        Out::Steps(s) => tell(&app, "steps", json!(s)),
        Out::Notice(code) => { log::warn!("notice: {code}"); tell(&app, "notice", json!(code)); }
        Out::Error { code, detail, incoming } => {
            log::error!("{code}: {detail}");
            tell(&app, "error", json!({"code": code, "detail": detail, "incoming": incoming}));
            if incoming {
                let app = app.clone();
                std::thread::spawn(move || { let _ = change(app.clone(), app.state(), json!({"incoming": false})); });
            } else {
                let app = app.clone(); // another thread, because the sound thread cannot wait for itself
                std::thread::spawn(move || end(&app));
            }
        }
    })
}

fn end(app: &AppHandle) {
    let old = app.state::<App>().pipeline.lock().unwrap().take();
    drop(old);
    set_status(app, "stopped");
}

fn begin(app: &AppHandle) -> Answer<()> {
    let state: State<App> = app.state();
    if state.busy.load(Relaxed) {
        return Err("busy".into());
    }
    let mut slot = state.pipeline.lock().unwrap();
    if slot.is_some() {
        return Ok(());
    }
    let s = state.shared.settings.read().unwrap().clone();
    if s.engine == "local" && !local::installed(&s.local_root()) {
        return Err("local_missing".into());
    }
    set_status(app, "connecting");
    match Pipeline::start(state.shared.clone(), state.runtime.handle().clone(), notify(app.clone())) {
        Ok(p) => { *slot = Some(p); Ok(()) }
        Err(e) => {
            drop(slot);
            set_status(app, "stopped");
            let known = ["no_mic", "no_cable", "no_output", "no_key", "language"];
            let text = e.to_string();
            Err(if known.contains(&text.as_str()) { text } else { format!("device: {e:#}") })
        }
    }
}

#[tauri::command(async)]
fn start(app: AppHandle) -> Answer<()> {
    begin(&app)
}

#[tauri::command(async)]
fn stop(app: AppHandle) {
    end(&app);
}

#[tauri::command]
fn set_mode(app: AppHandle, state: State<App>, mode: u8) {
    let mode = mode.min(pipeline::MUTE);
    state.shared.mode.store(mode, Relaxed);
    if let Some(p) = &*state.pipeline.lock().unwrap() {
        p.set_mode(mode);
    }
    tell(&app, "mode", json!(mode));
}

fn on_hotkey(app: &AppHandle, name: &str, down: bool) {
    let state: State<App> = app.state();
    let toggle = |goal: u8| {
        let mode = if state.shared.mode.load(Relaxed) == goal { pipeline::TRANSLATE } else { goal };
        set_mode(app.clone(), app.state(), mode);
    };
    match (name, down) {
        ("ptt", _) => state.shared.ptt.store(down, Relaxed),
        ("translate", true) => toggle(pipeline::PASS),
        ("mute", true) => toggle(pipeline::MUTE),
        ("overlay", true) => {
            let on = state.shared.settings.read().unwrap().overlay;
            let _ = change(app.clone(), app.state(), json!({"overlay": !on}));
        }
        _ => {}
    }
}

// ---- transcript --------------------------------------------------------------------------

#[tauri::command]
fn clear_text(state: State<App>) {
    state.transcript.lock().unwrap().clear();
}

enum Ask { Save(&'static str), File, Folder }

/// The dialog of Windows for files. It can hang before it appears, for example because of a cloud
/// drive that does not answer. Then the user is told, and nothing waits for ever.
fn choose(app: &AppHandle, ask: Ask, kind: &str) -> Answer<Option<std::path::PathBuf>> {
    let (tx, rx) = std::sync::mpsc::channel();
    #[cfg(windows)]
    let main = app.get_webview_window("main").and_then(|w| w.hwnd().ok()).map_or(0, |h| h.0 as isize);
    #[cfg(not(windows))]
    let main = 0;
    let mut dialog = app.dialog().file();
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    if !kind.is_empty() { dialog = dialog.add_filter(kind.to_uppercase(), &[kind]); }
    let answer = move |path: Option<tauri_plugin_dialog::FilePath>| { let _ = tx.send(path); };
    match ask {
        Ask::Save(name) => dialog.set_file_name(name).save_file(answer),
        Ask::File => dialog.pick_file(answer),
        Ask::Folder => dialog.pick_folder(answer),
    }
    let (start, mut seen) = (std::time::Instant::now(), false);
    loop {
        match rx.recv_timeout(std::time::Duration::from_millis(200)) {
            Ok(path) => return path.map(|p| p.into_path().map_err(words)).transpose(),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return Err("dialog".into()),
            Err(_) => {}
        }
        seen = seen || support::dialog_open(main);
        if !seen && start.elapsed().as_secs() >= 8 {
            log::error!("Windows did not open its file dialog");
            return Err("dialog".into());
        }
    }
}

/// Where to save: as the user chose, or in the downloads when Windows shows no dialog.
fn save_to(app: &AppHandle, name: &'static str) -> Answer<Option<std::path::PathBuf>> {
    let kind = name.rsplit('.').next().unwrap_or("");
    choose(app, Ask::Save(name), kind).or_else(|e| if e == "dialog" { Ok(Some(support::free_name(name))) } else { Err(e) })
}

/// `names` holds the translated names of the speakers.
#[tauri::command(async)]
fn save_text(app: AppHandle, state: State<App>, names: BTreeMap<String, String>) -> Answer<Option<String>> {
    let text: String = state.transcript.lock().unwrap().lines.iter()
        .map(|l| format!("{}: {}\r\n", names.get(l.kind).map_or(l.kind, |n| n), l.text)).collect();
    let Some(path) = save_to(&app, "RustyTranslationNow.txt")? else { return Ok(None) };
    std::fs::write(&path, format!("\u{feff}{text}")).map_err(words)?;
    Ok(Some(path.display().to_string()))
}

#[tauri::command(async)]
fn check_update() -> Answer<Value> {
    support::update().map_err(|e| { log::error!("update check: {e:#}"); format!("{e:#}") })
}

/// Returns where the report was saved.
#[tauri::command(async)]
fn save_report(app: AppHandle, state: State<App>) -> Answer<Option<String>> {
    let s = state.shared.settings.read().unwrap().clone();
    let Some(path) = save_to(&app, "RustyTranslationNow-report.txt")? else { return Ok(None) };
    std::fs::write(&path, format!("\u{feff}{}", support::report(&s))).map_err(words)?;
    Ok(Some(path.display().to_string()))
}

// ---- checks, voice sample, local engine --------------------------------------------------

/// Keeps other uses of the microphone out until it is dropped.
struct Busy<'a>(&'a AtomicBool);

impl<'a> Busy<'a> {
    fn take(state: &'a App) -> Answer<Self> {
        if state.pipeline.lock().unwrap().is_some() {
            return Err("running".into());
        }
        if state.busy.swap(true, Relaxed) { Err("busy".into()) } else { Ok(Self(&state.busy)) }
    }
}

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0.store(false, Relaxed);
    }
}

#[tauri::command(async)]
fn check_computer(app: AppHandle, state: State<App>) -> Answer<()> {
    let _busy = Busy::take(&state)?;
    let s = state.shared.settings.read().unwrap().clone();
    check::run(&s, &settings::key(&s.engine), state.runtime.handle(), &|i| tell(&app, "check", json!(i)));
    Ok(())
}

/// The recorded sentence, through the engine and the virtual microphone, and back.
#[tauri::command(async)]
fn full_check(app: AppHandle, state: State<App>) -> Answer<()> {
    let _busy = Busy::take(&state)?;
    let s = state.shared.settings.read().unwrap().clone();
    let limit = s.daily_limit as f64 * 60.0;
    if limit > 0.0 && settings::price(&s.engine).is_some() && state.shared.usage.lock().unwrap().of(&s.engine) >= limit {
        return Err("limit".into());
    }
    let sent = fulltest::run(&s, &settings::key(&s.engine), state.runtime.handle(), &|i| {
        if i.status == "fail" { log::warn!("full check: {} {} {}", i.id, i.why, i.info); }
        tell(&app, "full", json!(i));
    });
    if sent > 0.0 {
        let mut usage = state.shared.usage.lock().unwrap();
        usage.add(&s.engine, sent);
        usage.save();
    }
    Ok(())
}

/// Clear names for the virtual microphone, or its own names back.
#[tauri::command(async)]
fn rename_mic(state: State<App>, ours: bool) -> Answer<()> {
    let _busy = Busy::take(&state)?;
    let result = rename::change(ours).map_err(|e| format!("{e:#}"));
    if let Err(e) = &result { log::error!("rename the microphone: {e}"); }
    result
}

#[tauri::command(async)]
fn check_local(state: State<App>) -> Vec<check::Item> {
    let root = state.shared.settings.read().unwrap().local_root();
    check::local(&root)
}

#[tauri::command(async)]
fn choose_folder(app: AppHandle, state: State<App>) -> Answer<Value> {
    if let Some(picked) = choose(&app, Ask::Folder, "")? {
        // Always a folder of our own, because removing the engine deletes it.
        // The second name is from before version 2.1.
        let own = ["RustyTranslationNow-Engine", "LiveTranslate-Engine"];
        let root = if own.iter().any(|n| picked.ends_with(n)) { picked }
                   else if picked.join(own[1]).exists() { picked.join(own[1]) } else { picked.join(own[0]) };
        change(app.clone(), app.state(), json!({"local_dir": root}))?;
    }
    let root = state.shared.settings.read().unwrap().local_root();
    Ok(json!({"root": root, "installed": local::installed(&root), "marks": local::marks_ready(&root), "voices": local::voices_ready(&root)}))
}

/// Only the part that reads Hebrew, for an engine that was installed before it was added.
#[tauri::command(async)]
fn install_marks(app: AppHandle, state: State<App>) -> Answer<()> {
    install_part(app, state, local::install_marks, 1166.0)
}

/// Only the clearer voice, for an engine that was installed before it was added.
#[tauri::command(async)]
fn install_voices(app: AppHandle, state: State<App>) -> Answer<()> {
    install_part(app, state, local::install_voices, 2283.0)
}

type Install = fn(&std::path::Path, &(dyn Fn(&str) + Sync), &std::sync::atomic::AtomicBool) -> anyhow::Result<()>;

fn install_part(app: AppHandle, state: State<App>, install: Install, megabytes: f64) -> Answer<()> {
    if state.installing.swap(true, Relaxed) {
        return Err("busy".into());
    }
    state.cancel.store(false, Relaxed);
    let root = state.shared.settings.read().unwrap().local_root();
    let result = install(&root, &|text| {
        let done: f64 = text.split(' ').next().and_then(|n| n.parse().ok()).unwrap_or(0.0);
        tell(&app, "install", json!({"percent": (done / megabytes * 100.0).min(100.0) as u8, "text": text}))
    }, &state.cancel).map_err(|e| format!("{e:#}"));
    state.installing.store(false, Relaxed);
    if let Err(e) = &result { log::error!("part of the local engine: {e}"); }
    result
}

#[tauri::command(async)]
fn install_local(app: AppHandle, state: State<App>) -> Answer<()> {
    if state.installing.swap(true, Relaxed) {
        return Err("busy".into());
    }
    state.cancel.store(false, Relaxed);
    let root = state.shared.settings.read().unwrap().local_root();
    let result = if check::local(&root).iter().any(|i| i.status == "fail") {
        Err("unsupported".to_string())
    } else {
        local::install(&root, &|percent, text| tell(&app, "install", json!({"percent": percent, "text": text})), &state.cancel)
            .map_err(|e| format!("{e:#}"))
    };
    state.installing.store(false, Relaxed);
    if let Err(e) = &result { log::error!("install: {e}"); }
    result
}

#[tauri::command]
fn cancel_install(state: State<App>) {
    state.cancel.store(true, Relaxed);
}

#[tauri::command(async)]
fn remove_local(state: State<App>) -> Answer<()> {
    if state.pipeline.lock().unwrap().is_some() || state.installing.load(Relaxed) {
        return Err("running".into());
    }
    local::remove(&state.shared.settings.read().unwrap().local_root()).map_err(words)
}

#[tauri::command(async)]
fn record_voice(app: AppHandle, state: State<App>) -> Answer<Settings> {
    let sound = {
        let _busy = Busy::take(&state)?;
        let name = state.shared.settings.read().unwrap().mic.clone();
        let mut mic = audio::Input::open(audio::Want::Named(&name)).map_err(words)?;
        let mut sound = vec![];
        let rate = mic.rate;
        while sound.len() < rate * 12 {
            std::thread::sleep(std::time::Duration::from_millis(50));
            mic.read(&mut sound);
            if !mic.alive() { return Err("no_mic".into()); }
        }
        (sound, rate)
    };
    let peak = sound.0.iter().fold(0f32, |a, v| a.max(v.abs()));
    if peak < 0.02 {
        return Err("quiet".into());
    }
    let loud: Vec<f32> = sound.0.iter().map(|v| v * 0.8 / peak).collect();
    if lt_core::dsp::speech_share(&loud, sound.1) < 0.3 {
        return Err("quiet".into());
    }
    let data = lt_core::dsp::to_i16(&loud);
    let path = settings::dir().join("my-voice.wav");
    std::fs::write(&path, voice::wav(&data, sound.1 as u32)).map_err(words)?;
    change(app.clone(), app.state(), json!({"voice_sample": path, "local_voice": "mine"}))
}

#[tauri::command(async)]
fn delete_voice(app: AppHandle, state: State<App>) -> Answer<Settings> {
    let path = state.shared.settings.read().unwrap().voice_sample.clone();
    // Never say that a recording of someone's voice is gone while it is still on the disk.
    match std::fs::remove_file(&path) {
        Err(e) if !path.is_empty() && e.kind() != std::io::ErrorKind::NotFound => return Err(format!("voice_file: {e}")),
        _ => {}
    }
    change(app.clone(), app.state(), json!({"voice_sample": ""}))
}

#[tauri::command]
fn save_profile(app: AppHandle, state: State<App>, name: String) -> Answer<Settings> {
    let s = state.shared.settings.read().unwrap().clone();
    let mut all = s.profiles.clone();
    all.insert(name, s.profile());
    change(app.clone(), app.state(), json!({"profiles": all}))
}

/// Languages of the guided reading: Hebrew or English.
#[tauri::command(async)]
fn my_voice(language: String) -> voice::State {
    voice::state(&language)
}

/// Records one sentence until `voice_stop`.
#[tauri::command(async)]
fn voice_line(state: State<App>, language: String, index: usize) -> Answer<voice::State> {
    let _busy = Busy::take(&state)?;
    state.cancel.store(false, Relaxed);
    let mic = state.shared.settings.read().unwrap().mic.clone();
    voice::record(&mic, &language, index, &state.cancel).map_err(words)?;
    Ok(voice::state(&language))
}

/// Ends a recorded sentence, or pauses the training.
#[tauri::command]
fn voice_stop(state: State<App>) {
    state.cancel.store(true, Relaxed);
}

#[tauri::command(async)]
fn voice_forget(language: String, index: usize) -> Answer<voice::State> {
    voice::forget(&language, index).map_err(words)?;
    Ok(voice::state(&language))
}

#[tauri::command(async)]
fn voice_hear(name: String, language: String) -> Answer<String> {
    Ok(data_address(&voice::listen(&name, &language).map_err(words)?))
}

#[tauri::command(async)]
fn voice_train(app: AppHandle, state: State<App>) -> Answer<()> {
    let _busy = Busy::take(&state)?;
    state.cancel.store(false, Relaxed);
    let root = state.shared.settings.read().unwrap().local_root();
    voice::train(&root, &|m| tell(&app, "train", m), &state.cancel).map_err(|e| { log::error!("training: {e:#}"); format!("{e:#}") })
}

#[tauri::command(async)]
fn voice_export(app: AppHandle) -> Answer<Option<String>> {
    let Some(path) = save_to(&app, "RustyTranslationNow-voice.zip")? else { return Ok(None) };
    voice::export(&path).map_err(words)?;
    Ok(Some(path.display().to_string()))
}

#[tauri::command(async)]
fn voice_import(app: AppHandle, state: State<App>) -> Answer<bool> {
    let _busy = Busy::take(&state)?;
    let Some(path) = choose(&app, Ask::File, "zip")? else { return Ok(false) };
    voice::import(&path).map_err(words)?;
    Ok(true)
}

#[tauri::command(async)]
fn voice_delete(app: AppHandle, state: State<App>) -> Answer<Settings> {
    let _busy = Busy::take(&state)?;
    voice::delete().map_err(|e| format!("voice_file: {e}"))?;
    let s = state.shared.settings.read().unwrap().clone();
    if s.local_voice != "trained" { return Ok(s); }
    change(app.clone(), app.state(), json!({"local_voice": if s.voice_sample.is_empty() { s.spare_voice } else { "mine".into() }}))
}

fn data_address(data: &[u8]) -> String {
    use base64::Engine as _;
    format!("data:audio/wav;base64,{}", base64::engine::general_purpose::STANDARD.encode(data))
}

/// A voice to listen to in the window, as a data address.
#[tauri::command(async)]
fn hear_voice(state: State<App>, name: String) -> Answer<String> {
    let data = if name == "trained" {
        voice::listen("after-en", "en").map_err(words)?
    } else if name == "mine" {
        std::fs::read(&state.shared.settings.read().unwrap().voice_sample).map_err(|e| format!("voice_gone: {e}"))?
    } else {
        local::built_in(&name).to_vec()
    };
    Ok(data_address(&data))
}

#[tauri::command(async)]
fn copy(text: String) -> Answer<()> {
    lt_core::clipboard::copy(&text).map_err(|e| { log::error!("copy: {e}"); words(e) })
}

/// Only addresses from this list can be opened. The window always gets the address back,
/// so that it can show it when the browser stays hidden or does not open.
#[tauri::command]
fn open(app: AppHandle, name: String) -> Answer<Value> {
    let url = match name.as_str() {
        "gemini" => "https://aistudio.google.com/apikey",
        "openai" => "https://platform.openai.com/api-keys",
        "palabra" => "https://platform.palabra.ai",
        "cable" => "https://vb-audio.com/Cable/",
        "driver" => "https://www.nvidia.com/Download/index.aspx",
        "releases" => support::RELEASES,
        "sound" if cfg!(windows) => "ms-settings:sound",
        "privacy" if cfg!(windows) => "ms-settings:privacy-microphone",
        "sound" if cfg!(target_os = "macos") => "x-apple.systempreferences:com.apple.Sound-Settings.extension",
        "privacy" if cfg!(target_os = "macos") => "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone",
        "sound" | "privacy" => return Ok(sound_settings()),
        _ => return Err("link".into()),
    };
    let result = app.opener().open_url(url, None::<&str>);
    if let Err(e) = &result { log::error!("open {url}: {e}"); }
    Ok(json!({"url": url, "opened": result.is_ok(), "detail": result.err().map(words).unwrap_or_default()}))
}

/// Every Linux desktop has its own program for this. The name is shown when none of them is there.
fn sound_settings() -> Value {
    let programs = [("gnome-control-center", "sound"), ("systemsettings", "kcm_pulseaudio"), ("pavucontrol", "")];
    let opened = programs.iter().any(|(program, page)| {
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        if *program == "gnome-control-center" && !desktop.contains("GNOME") || *program == "systemsettings" && !desktop.contains("KDE") { return false; }
        std::process::Command::new(program).args(Some(page).filter(|p| !p.is_empty())).spawn().is_ok()
    });
    json!({"url": "pavucontrol", "opened": opened, "detail": ""})
}

// ---- windows -----------------------------------------------------------------------------

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let made = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title(settings::NAME).inner_size(1040.0, 720.0).min_inner_size(760.0, 560.0).center().build();
    if let Err(e) = made { log::error!("window: {e}"); }
}

fn show_overlay(app: &AppHandle, on: bool) {
    if let Some(w) = app.get_webview_window("overlay") {
        if !on { let _ = w.close(); }
        return;
    }
    if !on { return; }
    let made = WebviewWindowBuilder::new(app, "overlay", WebviewUrl::App("overlay.html".into()))
        .title(settings::NAME).inner_size(820.0, 190.0).transparent(true).decorations(false).shadow(false)
        .always_on_top(true).skip_taskbar(true).focused(false).resizable(true).build();
    match made {
        Ok(w) => if let Ok(Some(m)) = w.primary_monitor() {
            let (screen, size) = (m.size(), w.outer_size().unwrap_or_default());
            let x = screen.width.saturating_sub(size.width) / 2;
            let y = screen.height.saturating_sub(size.height + 90);
            let _ = w.set_position(tauri::PhysicalPosition::new(x as i32, y as i32));
        },
        Err(e) => log::error!("overlay: {e}"),
    }
}

fn tray_menu(app: &AppHandle, ui: &str) -> tauri::Result<Menu<tauri::Wry>> {
    let words = match ui {
        "he" => ["פתיחה", "התחלה / עצירה", "יציאה"],
        "de" => ["Öffnen", "Start / Stopp", "Beenden"],
        "ja" => ["開く", "開始 / 停止", "終了"],
        "pl" => ["Otwórz", "Start / stop", "Zakończ"],
        "ru" => ["Открыть", "Старт / стоп", "Выход"],
        "uk" => ["Відкрити", "Старт / стоп", "Вийти"],
        _ => ["Open", "Start / stop", "Quit"],
    };
    let item = |id: &str, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);
    Menu::with_items(app, &[&item("show", words[0])?, &item("run", words[1])?, &item("quit", words[2])?])
}

fn tray(app: &AppHandle, ui: &str) -> tauri::Result<()> {
    TrayIconBuilder::with_id("main").icon(app.default_window_icon().unwrap().clone()).tooltip(settings::NAME)
        .menu(&tray_menu(app, ui)?).show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id().as_ref() {
            "show" => show_main(app),
            "run" => {
                let app = app.clone();
                std::thread::spawn(move || if running(&app) { end(&app) } else if let Err(code) = begin(&app) {
                    show_main(&app);
                    std::thread::sleep(std::time::Duration::from_millis(900)); // the new window has to load
                    tell(&app, "error", json!({"code": code, "detail": "", "incoming": false}));
                });
            }
            _ => app.exit(0),
        })
        .on_tray_icon_event(|tray, e| if let TrayIconEvent::Click { button: MouseButton::Left, .. } = e {
            show_main(tray.app_handle());
        }).build(app)?;
    Ok(())
}

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    if arguments.get(1).is_some_and(|a| a == rename::ARGUMENT) {
        std::process::exit(rename::main(arguments.get(2).is_some_and(|a| a == "on")));
    }
    if let Some(data) = settings::portable().filter(|_| std::env::var_os("WEBVIEW2_USER_DATA_FOLDER").is_none()) {
        std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", data.join("window")); // no other thread runs yet
    }
    let log_path = settings::dir().join("app.log");
    if std::fs::metadata(&log_path).is_ok_and(|m| m.len() > 1_000_000) {
        let _ = std::fs::remove_file(&log_path);
    }
    if let Ok(file) = std::fs::OpenOptions::new().create(true).append(true).open(&log_path) {
        let config = simplelog::ConfigBuilder::new().add_filter_allow_str("lt_core").add_filter_allow_str("RustyTranslationNow").build();
        let _ = simplelog::WriteLogger::init(log::LevelFilter::Info, config, file);
    }
    // A fault inside the program is written down and shown, never swallowed.
    std::panic::set_hook(Box::new(|info| {
        log::error!("fault: {info}");
        if let Some(app) = WINDOW.get() {
            tell(app, "error", json!({"code": "fault", "detail": info.to_string(), "incoming": true}));
        }
    }));
    match settings::take_over() {
        Ok(true) => log::info!("settings of LiveTranslate were copied"),
        Ok(false) => {}
        Err(e) => log::error!("settings of LiveTranslate were not copied: {e:#}"),
    }
    lt_core::virtual_mic::prepare();
    let s = Settings::load();
    let ui = s.ui.clone();
    let keys: hotkeys::Bindings = Arc::new(Mutex::new(s.hotkeys.clone()));
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("runtime");
    let state = App { shared: Shared::new(s), pipeline: Mutex::new(None), transcript: Default::default(),
        status: Mutex::new("stopped"), keys: keys.clone(), runtime, busy: AtomicBool::new(false),
        installing: AtomicBool::new(false), cancel: AtomicBool::new(false) };

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show_main(app)))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(state)
        .invoke_handler(tauri::generate_handler![load, change, save_key, devices, levels, usage, start, stop, set_mode,
            clear_text, save_text, check_computer, full_check, rename_mic, check_local, choose_folder, install_local, install_marks, install_voices, cancel_install,
            remove_local, record_voice, delete_voice, save_profile, open, copy, hear_voice, check_update, save_report,
            my_voice, voice_line, voice_stop, voice_forget, voice_hear, voice_train, voice_export, voice_import, voice_delete])
        .setup(move |app| {
            let handle = app.handle().clone();
            let _ = WINDOW.set(handle.clone());
            tray(&handle, &ui)?;
            show_main(&handle);
            if handle.state::<App>().shared.settings.read().unwrap().overlay {
                show_overlay(&handle, true);
            }
            hotkeys::start(keys, move |name, down| on_hotkey(&handle, name, down));
            Ok(())
        })
        .on_window_event(|w, e| if let (WindowEvent::Destroyed, "main") = (e, w.label()) {
            // While translating, closing the window only frees its memory. The tray icon stays.
            if !running(w.app_handle()) && !w.state::<App>().installing.load(Relaxed) {
                w.app_handle().exit(0);
            }
        })
        .build(tauri::generate_context!()).expect("the app could not start");
    app.run(|app, e| match e {
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => show_main(app), // a click on the icon in the Dock
        RunEvent::ExitRequested { api, code: None, .. } => api.prevent_exit(),
        RunEvent::Exit => {
            let state: State<App> = app.state();
            state.cancel.store(true, Relaxed);
            drop(state.pipeline.lock().unwrap().take());
        }
        _ => {}
    });
}
