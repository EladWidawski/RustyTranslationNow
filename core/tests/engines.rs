//! Engines against a local WebSocket server, and the local engine against a small script.
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use futures_util::{SinkExt, StreamExt};
use lt_core::engine::{self, Cloud, Event, Mode};
use serde_json::{json, Value};
use tokio::net::TcpListener;
use tokio::sync::{mpsc, watch};
use tokio_tungstenite::tungstenite::{handshake::server::{ErrorResponse, Request, Response}, Message};

type Seen = Arc<Mutex<Vec<Value>>>;

/// Each connection takes the next script: replies sent after the first message, then it echoes on.
async fn server(scripts: Vec<Result<Vec<Value>, (u16, &'static str)>>) -> (String, Seen, Seen) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}", listener.local_addr().unwrap());
    let (seen, headers): (Seen, Seen) = Default::default();
    let (seen2, headers2) = (seen.clone(), headers.clone());
    tokio::spawn(async move {
        for script in scripts {
            let (tcp, _) = listener.accept().await.unwrap();
            let refuse = script.clone().err();
            let headers = headers2.clone();
            let ws = tokio_tungstenite::accept_hdr_async(tcp, |r: &Request, ok: Response| {
                let get = |k: &str| r.headers().get(k).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
                headers.lock().unwrap().push(json!([get("x-goog-api-key"), get("authorization")]));
                match refuse {
                    Some((code, body)) => {
                        let mut e = ErrorResponse::new(Some(body.to_string()));
                        *e.status_mut() = code.try_into().unwrap();
                        Err(e)
                    }
                    None => Ok(ok),
                }
            }).await;
            let Ok(mut ws) = ws else { continue };
            let seen = seen2.clone();
            tokio::spawn(async move {
                let mut script = script.unwrap_or_default();
                while let Some(Ok(m)) = ws.next().await {
                    let Ok(text) = m.to_text() else { continue };
                    if text.is_empty() { continue; }
                    seen.lock().unwrap().push(serde_json::from_str(text).unwrap());
                    for reply in script.drain(..) {
                        // Gemini sends JSON in binary frames.
                        let _ = ws.send(Message::binary(reply.to_string().into_bytes())).await;
                    }
                }
            });
        }
    });
    (url, seen, headers)
}

fn cloud(engine: &str, url: &str) -> Cloud {
    Cloud { engine: engine.into(), key: "k".repeat(53), source: "he".into(), target: "en".into(), echo: true,
            clone_voice: false, url: Some(url.into()) }
}

struct Run { events: Arc<Mutex<Vec<Event>>>, audio: mpsc::Sender<Vec<i16>>, stop: watch::Sender<bool>, task: tokio::task::JoinHandle<()> }

fn start(cloud: Cloud) -> Run {
    let events: Arc<Mutex<Vec<Event>>> = Default::default();
    let sink = events.clone();
    let (audio, rx) = mpsc::channel(100);
    let (stop, stop_rx) = watch::channel(false);
    let task = tokio::spawn(engine::run(cloud, rx, stop_rx, Arc::new(move |e| sink.lock().unwrap().push(e))));
    Run { events, audio, stop, task }
}

async fn until(what: impl Fn() -> bool) {
    for _ in 0..500 {
        if what() { return; }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("timed out");
}

fn sound(v: i16) -> String {
    B64.encode(v.to_le_bytes())
}

#[tokio::test]
async fn gemini_translates_and_survives_the_end_of_a_session() {
    let (url, seen, headers) = server(vec![
        Ok(vec![json!({"setupComplete": {}}),
                json!({"serverContent": {"inputTranscription": {"text": "שלום"}, "outputTranscription": {"text": "Hello"},
                    "modelTurn": {"parts": [{"inlineData": {"data": sound(7), "mimeType": "audio/pcm"}}]}}}),
                json!({"goAway": {"timeLeft": "5s"}})]),
        Ok(vec![json!({"setupComplete": {}})]),
    ]).await;
    let r = start(cloud("gemini", &url));
    let events = r.events.clone();
    until(|| events.lock().unwrap().iter().filter(|e| **e == Event::Ready).count() == 2).await;
    r.audio.send(vec![1, 2]).await.unwrap();
    until(|| seen.lock().unwrap().len() == 3).await;
    r.stop.send(true).unwrap();
    r.task.await.unwrap();
    let e = events.lock().unwrap();
    assert!(e.contains(&Event::Audio(vec![7], 24_000)));
    assert!(e.contains(&Event::Text { target: false, text: "שלום".into(), mode: Mode::Append }));
    assert!(!e.iter().any(|e| matches!(e, Event::Failed(..))));
    let s = seen.lock().unwrap();
    assert_eq!(s[0]["setup"]["generationConfig"]["translationConfig"]["targetLanguageCode"], "en");
    assert_eq!(s[2]["realtimeInput"]["audio"]["data"], B64.encode([1, 0, 2, 0]));
    assert_eq!(headers.lock().unwrap()[0][0], "k".repeat(53));
}

#[tokio::test]
async fn openai_messages_and_optional_captions() {
    let (url, seen, headers) = server(vec![Ok(vec![
        json!({"type": "session.created"}), json!({"type": "session.updated"}),
        json!({"type": "error", "error": {"message": "bad", "param": "session.audio.input.transcription"}}),
        json!({"type": "session.output_transcript.delta", "delta": "Hi"}),
        json!({"type": "session.output_audio.delta", "delta": sound(9)})])]).await;
    let r = start(cloud("openai", &url));
    until(|| r.events.lock().unwrap().contains(&Event::Audio(vec![9], 24_000))).await;
    r.stop.send(true).unwrap();
    assert_eq!(seen.lock().unwrap()[0]["session"]["audio"]["output"]["language"], "en");
    assert!(headers.lock().unwrap()[0][1].as_str().unwrap().starts_with("Bearer k"));
    assert!(!r.events.lock().unwrap().iter().any(|e| matches!(e, Event::Failed(..))));
}

#[tokio::test]
async fn palabra_messages_with_text_data() {
    let status = json!({"command": "set_task", "task_status": "running"}).to_string();
    let (url, seen, _) = server(vec![Ok(vec![
        json!({"message_type": "task_status", "data": status}),
        json!({"message_type": "partial_translated_transcription", "data": {"transcription": {"text": "Hel"}}}),
        json!({"message_type": "translated_transcription", "data": {"transcription": {"text": "Hello"}}}),
        json!({"message_type": "output_audio_data", "data": {"data": sound(3)}})])]).await;
    let r = start(cloud("palabra", &url));
    until(|| r.events.lock().unwrap().contains(&Event::Audio(vec![3], 24_000))).await;
    r.stop.send(true).unwrap();
    let e = r.events.lock().unwrap();
    assert!(e.contains(&Event::Text { target: true, text: "Hel".into(), mode: Mode::Partial }));
    assert!(e.contains(&Event::Text { target: true, text: "Hello".into(), mode: Mode::Final }));
    let p = &seen.lock().unwrap()[0]["data"]["pipeline"];
    assert_eq!((&p["transcription"]["source_language"], &p["translations"][0]["target_language"]), (&json!("he"), &json!("en-us")));
    // Hebrew is not in Palabra's fast model, Spanish is.
    assert!(p["translations"][0].get("translation_model").is_none());
    let fast = Cloud { source: "es".into(), ..cloud("palabra", "") }.hello("");
    assert_eq!(fast["data"]["pipeline"]["translations"][0]["translation_model"], "delta2");
}

#[tokio::test]
async fn refusals_are_explained_and_not_repeated() {
    for (code, body, kind) in [(401, "Request had invalid authentication credentials", "auth"),
                               (429, "You exceeded your current quota", "quota"),
                               (400, "User location is not supported for the API use.", "region")] {
        let (url, _, headers) = server(vec![Err((code, body)), Err((code, body))]).await;
        let r = start(cloud("gemini", &url));
        r.task.await.unwrap();
        let e = r.events.lock().unwrap();
        assert!(matches!(e.last(), Some(Event::Failed(k, _)) if k == kind), "{e:?}");
        assert_eq!(headers.lock().unwrap().len(), 1);
    }
}

#[tokio::test]
async fn a_refused_key_is_not_repeated() {
    let (url, _, _) = server(vec![Err((401, "Incorrect API key provided: sk-ab-cd****************12-34. See sk-abcdef123456 or AQ.Ab8abcdefgh"))]).await;
    let (kind, detail) = engine::verify(cloud("openai", &url)).await;
    assert_eq!(kind, "auth");
    assert!(detail.matches("[key]").count() == 3 && !detail.contains("12") && !detail.contains("sk-"), "{detail}");
}

#[tokio::test]
async fn older_gemini_model_is_tried_and_network_errors_are_retried() {
    let (url, seen, _) = server(vec![Err((404, "models/x is not found")), Err((503, "busy")),
                                     Ok(vec![json!({"setupComplete": {}})])]).await;
    let r = start(cloud("gemini", &url));
    until(|| r.events.lock().unwrap().contains(&Event::Ready)).await;
    r.stop.send(true).unwrap();
    assert_eq!(seen.lock().unwrap()[0]["setup"]["model"], format!("models/{}", engine::GEMINI[1]));
}

#[tokio::test]
async fn key_checks() {
    let (url, _, _) = server(vec![Ok(vec![json!({"setupComplete": {}})])]).await;
    assert_eq!(engine::verify(cloud("gemini", &url)).await.0, "ok");
    let (url, _, _) = server(vec![Err((403, "no access"))]).await;
    assert_eq!(engine::verify(cloud("gemini", &url)).await.0, "auth");
    assert_eq!(engine::verify(Cloud { key: "AQ.Ab...x".into(), ..cloud("gemini", "") }).await.0, "cut");
    assert_eq!(engine::clean_key(" \"\u{200f}AQ.x\n\" "), "AQ.x");
}

#[cfg(unix)]
#[tokio::test]
async fn local_program_protocol() {
    let script = r#"import sys, json
c = json.loads(sys.stdin.readline())
print("noise from a library")
print(json.dumps({"t": "ready"}), flush=True)
m = json.loads(sys.stdin.readline())
print(json.dumps({"t": "target", "text": c["target"]}), flush=True)
print(json.dumps({"t": "audio", "d": m["d"], "sr": 24000}), flush=True)
sys.exit(3)"#;
    let mut command = std::process::Command::new("python3");
    command.args(["-c", script]);
    let events: Arc<Mutex<Vec<Event>>> = Default::default();
    let sink = events.clone();
    let sink: engine::Sink = Arc::new(move |e| sink.lock().unwrap().push(e));
    let (tx, rx) = mpsc::channel(10);
    let (_stop, mut stop_rx) = watch::channel(false);
    let events2 = events.clone();
    tokio::spawn(async move {
        until(|| events2.lock().unwrap().contains(&Event::Ready)).await;
        tx.send(vec![5, 6]).await.unwrap();
        tokio::time::sleep(Duration::from_secs(5)).await;
    });
    let log = std::env::temp_dir().join("lt-test.log");
    let e = lt_core::local::talk(command, &Default::default(), lt_core::local::Feed::Audio(rx), &mut stop_rx, &sink, &log).await.unwrap_err();
    assert!(e.to_string().contains('3'), "{e}");
    assert!(events.lock().unwrap().contains(&Event::Audio(vec![5, 6], 24_000)));
}

/// Cloud text is spoken by the local voice, and the service's voice is back when that fails.
#[tokio::test]
async fn the_local_voice_speaks_cloud_translations() {
    let say = |text: &str, v: i16| json!({"serverContent": {"outputTranscription": {"text": text},
        "modelTurn": {"parts": [{"inlineData": {"data": sound(v)}}]}}});
    let (url, _, _) = server(vec![Ok(vec![json!({"setupComplete": {}}), say("Good morning. How", 7), say(" are you", 7)])]).await;
    let events: Arc<Mutex<Vec<Event>>> = Default::default();
    let log = events.clone();
    let sink: engine::Sink = Arc::new(move |e| log.lock().unwrap().push(e));
    let (_audio, rx) = mpsc::channel(10);
    let (stop, stop_rx) = watch::channel(false);
    let heard: Arc<Mutex<Vec<String>>> = Default::default();
    let texts2 = heard.clone();
    let (loaded, wait_load) = tokio::sync::oneshot::channel::<()>();
    let task = tokio::spawn(lt_core::hybrid::with_speaker(cloud("gemini", &url), rx, stop_rx, sink, false, move |mut texts, _, out| async move {
        out(Event::Ready);
        let _ = loaded.send(());
        while let Some(text) = texts.recv().await {
            texts2.lock().unwrap().push(text);
            out(Event::Audio(vec![1], 24_000));
            if texts2.lock().unwrap().len() == 2 { break; }
        }
        anyhow::bail!("gone")
    }));
    wait_load.await.unwrap();
    until(|| events.lock().unwrap().contains(&Event::Notice("hybrid_failed".into()))).await;
    assert_eq!(*heard.lock().unwrap(), ["Good morning.", "How are you"]);
    let e = events.lock().unwrap().clone();
    assert!(e.contains(&Event::Audio(vec![1], 24_000)) && !e.contains(&Event::Audio(vec![7], 24_000)), "{e:?}");
    assert!(e.contains(&Event::Text { target: true, text: " are you".into(), mode: Mode::Append }));
    stop.send(true).unwrap();
    task.await.unwrap();
}

/// With the installed engine: LT_ENGINE=<folder> cargo test -p lt-core real_voice -- --ignored --nocapture
#[tokio::test]
#[ignore]
async fn real_voice_for_cloud_text() {
    let Some(root) = std::env::var_os("LT_ENGINE") else { panic!("LT_ENGINE is not set") };
    let part = |text: &str| json!({"serverContent": {"outputTranscription": {"text": text}, "modelTurn": {"parts": [{"inlineData": {"data": sound(7)}}]}}});
    // The server speaks only when the voice is ready.
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let late = format!("ws://{}", listener.local_addr().unwrap());
    let (go, mut gone) = mpsc::channel::<()>(1);
    tokio::spawn(async move {
        let mut ws = tokio_tungstenite::accept_async(listener.accept().await.unwrap().0).await.unwrap();
        ws.next().await;
        ws.send(Message::text(json!({"setupComplete": {}}).to_string())).await.unwrap();
        gone.recv().await;
        for text in ["Hello, how are", " you doing today? I live", " in a small town."] {
            ws.send(Message::text(part(text).to_string())).await.unwrap();
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
        tokio::time::sleep(Duration::from_secs(30)).await;
    });
    let s = lt_core::settings::Settings { own_speaker: true, local_dir: root.to_string_lossy().into(), local_voice: "woman".into(), ..Default::default() };
    let (tx, mut events) = mpsc::unbounded_channel();
    let started = std::time::Instant::now();
    let sink: engine::Sink = Arc::new(move |e| { let _ = tx.send((std::time::Instant::now(), e)); });
    let (_audio, rx) = mpsc::channel(10);
    let (stop, stop_rx) = watch::channel(false);
    let task = tokio::spawn(lt_core::hybrid::run(cloud("gemini", &late), s, rx, stop_rx, sink, true));
    let (mut sentence, mut samples, mut first) = (None, 0, None);
    while let Ok(Some((at, e))) = tokio::time::timeout(Duration::from_secs(if first.is_some() { 5 } else { 90 }), events.recv()).await {
        match e {
            Event::Ready => { println!("voice ready after {:.1} s", started.elapsed().as_secs_f32()); go.send(()).await.unwrap(); }
            Event::Text { target: true, text, .. } => if text.contains('?') { sentence = Some(at); },
            Event::Audio(pcm, rate) => {
                assert!(pcm.len() > 1, "the service's own voice was heard");
                if first.is_none() { first = Some(at); println!("first sound {:.2} s after the sentence", (at - sentence.unwrap()).as_secs_f32()); }
                samples += pcm.len();
                assert_eq!(rate, 24_000);
            }
            Event::Notice(n) | Event::Failed(n, _) => panic!("{n}"),
            _ => {}
        }
    }
    println!("{:.1} s of speech", samples as f32 / 24_000.0);
    assert!(samples > 24_000);
    stop.send(true).unwrap();
    task.await.unwrap();
}

/// A real session with a real key, for GitHub Actions or a developer:
/// GEMINI_API_KEY=... cargo test -p lt-core live_gemini -- --ignored --nocapture
#[tokio::test]
#[ignore]
async fn live_gemini() {
    let key = std::env::var("GEMINI_API_KEY").expect("GEMINI_API_KEY is not set");
    let mut c = cloud("gemini", "");
    (c.key, c.url, c.source, c.target) = (engine::clean_key(&key), None, "en".into(), "es".into());
    // The built-in voice says an English sentence, at 24 kHz. Two of three samples make 16 kHz.
    let speech: Vec<i16> = include_bytes!("../voices/man.wav")[44..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
    let mut speech: Vec<i16> = speech.chunks_exact(3).flat_map(|c| [c[0], ((c[1] as i32 + c[2] as i32) / 2) as i16]).collect();
    speech.resize(speech.len() + 16_000 * 4, 0);
    let r = start(c);
    let (events, begin) = (r.events.clone(), std::time::Instant::now());
    let mut sent = false;
    let has = |what: &dyn Fn(&Event) -> bool| events.lock().unwrap().iter().any(what);
    while begin.elapsed() < Duration::from_secs(45) {
        if let Some(Event::Failed(kind, detail)) = events.lock().unwrap().iter().find(|e| matches!(e, Event::Failed(..))) { panic!("{kind}: {detail}"); }
        if !sent && has(&|e| *e == Event::Ready) {
            sent = true;
            println!("connected after {:.1} s", begin.elapsed().as_secs_f32());
            for part in speech.chunks(640) {
                r.audio.send(part.to_vec()).await.unwrap();
                tokio::time::sleep(Duration::from_millis(40)).await;
            }
        }
        if sent && has(&|e| matches!(e, Event::Text { target: true, .. })) && has(&|e| matches!(e, Event::Audio(..))) { break; }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    r.stop.send(true).unwrap();
    r.task.await.unwrap();
    let said: String = events.lock().unwrap().iter().filter_map(|e| match e { Event::Text { target: true, text, .. } => Some(text.as_str()), _ => None }).collect();
    println!("translation: {said}");
    assert!(!said.trim().is_empty(), "no translation");
    assert!(has(&|e| matches!(e, Event::Audio(..))), "no voice");
}
