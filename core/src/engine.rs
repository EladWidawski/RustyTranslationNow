//! Cloud engines. One streaming WebSocket session at a time, reconnected without losing speech.
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::sync::{mpsc, watch};
use tokio_tungstenite::tungstenite::{client::IntoClientRequest, http::Request, Error as WsError, Message};

use crate::lang;

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Connecting,
    Ready,
    Reconnecting,
    /// PCM and its sample rate.
    Audio(Vec<i16>, usize),
    Text { target: bool, text: String, mode: Mode },
    /// Something the user should know, while the engine goes on.
    Notice(String),
    /// Seconds in the local engine: pause, listening, translation, voice, and all together.
    Steps([f32; 5]),
    /// The engine has stopped: a code the UI can explain, and the server's words.
    Failed(String, String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mode {
    /// Continues the current line.
    Append,
    /// Replaces the unfinished end of the line.
    Partial,
    /// Replaces it for good.
    Final,
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self { Mode::Append => "append", Mode::Partial => "partial", Mode::Final => "final" }
    }
}

pub type Sink = Arc<dyn Fn(Event) + Send + Sync>;

#[derive(Clone, Debug)]
pub struct Cloud {
    pub engine: String,
    pub key: String,
    pub source: String,
    pub target: String,
    pub echo: bool,
    pub clone_voice: bool,
    /// Tests point this at a local server.
    pub url: Option<String>,
}

/// Newest first. A model that the key cannot use is skipped.
pub const GEMINI: [&str; 2] = ["gemini-4-live-translate", "gemini-3.5-live-translate-preview"];
const MAX_FAILURES: u32 = 6;

impl Cloud {
    pub fn input_rate(&self) -> usize {
        if self.engine == "gemini" { 16_000 } else { 24_000 }
    }

    /// Small blocks shorten the delay. Palabra documents 320 ms as its best block.
    pub fn block_ms(&self) -> usize {
        if self.engine == "palabra" { 320 } else { 40 }
    }

    fn request(&self) -> Result<Request<()>> {
        let (url, header, value) = match self.engine.as_str() {
            "gemini" => ("wss://generativelanguage.googleapis.com/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContent".to_string(),
                         "x-goog-api-key", self.key.clone()),
            "openai" => ("wss://api.openai.com/v1/realtime/translations?model=gpt-realtime-translate".into(),
                         "authorization", format!("Bearer {}", self.key)),
            _ => {
                let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos();
                (format!("wss://streaming.palabra.ai/streaming-api/{seed:x}/v1/speech-to-speech/stream"),
                 "authorization", format!("Bearer {}", self.key))
            }
        };
        let mut request = self.url.clone().unwrap_or(url).into_client_request()?;
        let mut value: tokio_tungstenite::tungstenite::http::HeaderValue = value.parse()?;
        value.set_sensitive(true);
        request.headers_mut().insert(header, value);
        Ok(request)
    }

    pub fn hello(&self, model: &str) -> Value {
        let target = lang::target_code(&self.engine, &self.target).unwrap_or("en");
        match self.engine.as_str() {
            "gemini" => json!({"setup": {
                "model": format!("models/{model}"),
                "generationConfig": {"responseModalities": ["AUDIO"], "translationConfig": {
                    "targetLanguageCode": target, "echoTargetLanguage": self.echo}},
                "inputAudioTranscription": {}, "outputAudioTranscription": {}}}),
            "openai" => json!({"type": "session.update", "session": {"audio": {"output": {"language": target}}}}),
            _ => {
                let source = lang::palabra_source(&self.source);
                let audio = json!({"type": "ws", "format": "pcm_s16le", "sample_rate": 24000, "channels": 1});
                let types = ["translated_transcription", "partial_transcription",
                             "partial_translated_transcription", "validated_transcription"];
                // Delta2 translates while the sentence is still being said, for these pairs only.
                let fast = ["en", "de", "es", "fr", "it", "nl", "ru"];
                let short = target.split('-').next().unwrap_or(target);
                let pipeline = if fast.contains(&source) && fast.contains(&short) && source != short && !self.clone_voice {
                    json!({"transcription": {"source_language": source, "detectable_languages": [], "diarize_speakers": false},
                        "translations": [{"target_language": short, "translation_model": "delta2",
                            "speech_generation": {"voice_cloning": false, "voice_id": "default_low",
                                "voice_timbre_detection": {"enabled": false, "high_timbre_voices": ["default_high"],
                                    "low_timbre_voices": ["default_low"]}}}],
                        "allowed_message_types": types})
                } else {
                    let voice = if self.clone_voice { json!({"voice_cloning": true}) }
                        else { json!({"voice_cloning": false, "voice_id": "default_low"}) };
                    json!({"preprocessing": {},
                        "transcription": {"source_language": source, "segment_confirmation_silence_threshold": 0.5},
                        "translations": [{"target_language": target, "speech_generation": voice}],
                        "allowed_message_types": types})
                };
                json!({"message_type": "set_task", "data": {
                    "input_stream": {"content_type": "audio", "source": audio},
                    "output_stream": {"content_type": "audio", "target": audio},
                    "pipeline": pipeline}})
            }
        }
    }

    fn encode(&self, pcm: &[i16]) -> String {
        let bytes: Vec<u8> = pcm.iter().flat_map(|v| v.to_le_bytes()).collect();
        let data = B64.encode(bytes);
        match self.engine.as_str() {
            "gemini" => format!(r#"{{"realtimeInput":{{"audio":{{"data":"{data}","mimeType":"audio/pcm;rate=16000"}}}}}}"#),
            "openai" => format!(r#"{{"type":"session.input_audio_buffer.append","audio":"{data}"}}"#),
            _ => format!(r#"{{"message_type":"input_audio_data","data":{{"data":"{data}"}}}}"#),
        }
    }
}

enum Step {
    Emit(Event),
    /// The server announced the end of the session.
    Renew,
    Fail(String),
}

fn pcm(v: &Value) -> Option<Vec<i16>> {
    let bytes = B64.decode(v.as_str()?).ok()?;
    Some(bytes.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect())
}

fn text(target: bool, v: &Value, mode: Mode) -> Option<Step> {
    let text = v.as_str().filter(|t| !t.is_empty())?.to_string();
    Some(Step::Emit(Event::Text { target, text, mode }))
}

fn parse(engine: &str, m: &Value) -> Vec<Step> {
    let mut out = vec![];
    match engine {
        "gemini" => {
            if m.get("setupComplete").is_some() {
                out.push(Step::Emit(Event::Ready));
            }
            let c = &m["serverContent"];
            out.extend(text(false, &c["inputTranscription"]["text"], Mode::Append));
            out.extend(text(true, &c["outputTranscription"]["text"], Mode::Append));
            for part in c["modelTurn"]["parts"].as_array().into_iter().flatten() {
                out.extend(pcm(&part["inlineData"]["data"]).map(|a| Step::Emit(Event::Audio(a, 24_000))));
            }
            if m.get("goAway").is_some() {
                out.push(Step::Renew);
            }
            if let Some(e) = m.get("error") {
                out.push(Step::Fail(e.to_string()));
            }
        }
        "openai" => match m["type"].as_str().unwrap_or("") {
            "session.updated" => out.push(Step::Emit(Event::Ready)),
            "session.output_audio.delta" => {
                out.extend(pcm(&m["delta"]).map(|a| Step::Emit(Event::Audio(a, 24_000))));
            }
            "session.output_transcript.delta" => out.extend(text(true, &m["delta"], Mode::Append)),
            "session.input_transcript.delta" => out.extend(text(false, &m["delta"], Mode::Append)),
            "session.closed" => out.push(Step::Renew),
            "error" => {
                let detail = m["error"].to_string();
                // Captions of the original are optional; translation goes on without them.
                if !detail.contains("transcription") {
                    out.push(Step::Fail(detail));
                }
            }
            _ => {}
        },
        _ => {
            // Some messages carry `data` as a JSON string.
            let data = match &m["data"] {
                Value::String(s) => serde_json::from_str(s).unwrap_or(Value::Null),
                other => other.clone(),
            };
            let words = &data["transcription"]["text"];
            match m["message_type"].as_str().unwrap_or("") {
                "task_status" if data["command"] == "set_task" => out.push(Step::Emit(Event::Ready)),
                "output_audio_data" => {
                    out.extend(pcm(&data["data"]).map(|a| Step::Emit(Event::Audio(a, 24_000))));
                }
                "partial_transcription" => out.extend(text(false, words, Mode::Partial)),
                "validated_transcription" => out.extend(text(false, words, Mode::Final)),
                "partial_translated_transcription" => out.extend(text(true, words, Mode::Partial)),
                "translated_transcription" => out.extend(text(true, words, Mode::Final)),
                "end_of_stream" => out.push(Step::Renew),
                "error" => out.push(Step::Fail(data.to_string())),
                _ => {}
            }
        }
    }
    out
}

/// auth | quota | region | model | network
pub fn classify(detail: &str) -> &'static str {
    let t = detail.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| t.contains(w));
    if has(&["location is not supported", "unsupported_country", "country, region"]) {
        "region"
    } else if has(&["quota", "resource_exhausted", "rate limit", "rate_limit", "billing", "insufficient", "not enough", "payment required", "http 429", "http 402"]) {
        "quota"
    } else if has(&["api key", "api_key", "unauthenticated", "unauthorized", "authentication", "access_token", "invalid token", "permission", "http 401", "http 403"]) {
        "auth"
    } else if has(&["is not found", "not supported for bidi", "model_not_found", "http 404"]) {
        "model"
    } else {
        "network"
    }
}

fn explain(e: &WsError) -> String {
    match e {
        WsError::Http(r) => {
            let body = r.body().as_ref().map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
            format!("HTTP {} {}", r.status().as_u16(), body.chars().take(400).collect::<String>())
        }
        other => other.to_string(),
    }
}

enum End {
    Stopped,
    Renew,
    Error(String),
}

/// Runs until `stop` changes or the engine fails for good.
pub async fn run(cloud: Cloud, mut audio: mpsc::Receiver<Vec<i16>>, mut stop: watch::Receiver<bool>, sink: Sink) {
    let mut models = if cloud.engine == "gemini" { GEMINI.to_vec() } else { vec![""] };
    let mut failures = 0u32;
    sink(Event::Connecting);
    loop {
        let mut ready = false;
        let end = session(&cloud, models[0], &mut audio, &mut stop, &sink, &mut ready).await;
        match end {
            End::Stopped => return,
            End::Renew => failures = 0,
            End::Error(detail) => {
                let detail = hide_keys(&detail.replace(&cloud.key, "[key]"));
                let kind = classify(&detail);
                log::warn!("{} session ended ({kind}): {detail}", cloud.engine);
                if kind == "model" && models.len() > 1 {
                    models.remove(0);
                    continue;
                }
                failures = if ready { 1 } else { failures + 1 };
                if kind != "network" || failures >= MAX_FAILURES {
                    sink(Event::Failed(kind.into(), detail));
                    return;
                }
                sink(Event::Reconnecting);
                let pause = Duration::from_millis(250 << failures.min(5));
                tokio::select! { _ = tokio::time::sleep(pause) => {}, _ = stop.changed() => return }
                continue;
            }
        }
        sink(Event::Reconnecting);
    }
}

async fn session(cloud: &Cloud, model: &str, audio: &mut mpsc::Receiver<Vec<i16>>,
                 stop: &mut watch::Receiver<bool>, sink: &Sink, ready: &mut bool) -> End {
    let request = match cloud.request() {
        Ok(r) => r,
        Err(e) => return End::Error(format!("api key: {e}")),
    };
    let connect = tokio::time::timeout(Duration::from_secs(10),
        // `true` turns off Nagle's algorithm, which would hold small audio blocks back.
        tokio_tungstenite::connect_async_with_config(request, None, true));
    let socket = tokio::select! {
        _ = stop.changed() => return End::Stopped,
        r = connect => match r {
            Err(_) => return End::Error("connection timed out".into()),
            Ok(Err(e)) => return End::Error(explain(&e)),
            Ok(Ok((s, _))) => s,
        }
    };
    let (mut write, mut read) = socket.split();
    if let Err(e) = write.send(Message::text(cloud.hello(model).to_string())).await {
        return End::Error(explain(&e));
    }
    if cloud.engine == "openai" {
        let captions = json!({"type": "session.update", "session": {"audio": {
            "input": {"transcription": {"model": "gpt-realtime-whisper"}}}}});
        if let Err(e) = write.send(Message::text(captions.to_string())).await {
            return End::Error(explain(&e));
        }
    }
    let started = Instant::now();
    let mut check = tokio::time::interval(Duration::from_secs(1));
    loop {
        tokio::select! {
            _ = stop.changed() => {
                let _ = tokio::time::timeout(Duration::from_millis(300), write.close()).await;
                return End::Stopped;
            }
            _ = check.tick() => if !*ready && started.elapsed() > Duration::from_secs(15) {
                return End::Error("the server did not confirm the session".into());
            },
            block = audio.recv(), if *ready => match block {
                None => return End::Stopped,
                Some(b) => if let Err(e) = write.send(Message::text(cloud.encode(&b))).await {
                    return End::Error(explain(&e));
                }
            },
            message = read.next() => {
                let value: Value = match message {
                    None => return End::Error("connection closed".into()),
                    Some(Err(e)) => return End::Error(explain(&e)),
                    Some(Ok(Message::Close(frame))) => {
                        let why = frame.map(|f| format!("{} {}", u16::from(f.code), f.reason)).unwrap_or_default();
                        return End::Error(format!("closed: {why}"));
                    }
                    Some(Ok(Message::Text(t))) => serde_json::from_str(&t).unwrap_or(Value::Null),
                    Some(Ok(Message::Binary(b))) => serde_json::from_slice(&b).unwrap_or(Value::Null),
                    Some(Ok(_)) => continue,
                };
                for step in parse(&cloud.engine, &value) {
                    match step {
                        Step::Renew => return End::Renew,
                        Step::Fail(detail) => return End::Error(detail),
                        Step::Emit(Event::Ready) => {
                            if !std::mem::replace(ready, true) { sink(Event::Ready); }
                        }
                        Step::Emit(e) => sink(e),
                    }
                }
            }
        }
    }
}

/// What a copy may add around a key: spaces, line breaks, quotes, invisible marks.
pub fn clean_key(text: &str) -> String {
    text.chars().filter(|c| c.is_ascii_graphic() && !"\"'`".contains(*c)).collect()
}

/// Services repeat a refused key, partly hidden. Even a part of it does not belong in a log.
fn hide_keys(text: &str) -> String {
    regex_lite::Regex::new(r"[\w.-]*\*{3,}[\w.*-]*|\b(?:sk-|AIza|AQ\.)[\w-]{6,}").unwrap().replace_all(text, "[key]").into_owned()
}

/// Key lists show a shortened key, and copying that text gives an unusable one.
pub fn looks_cut(text: &str) -> bool {
    text.contains("...") || text.contains(['…', '*', '•']) || clean_key(text).len() < 20
}

/// Opens a real translation session and closes it. A key can be good for other
/// requests and still be refused for translation, so nothing less is proof.
pub async fn verify(cloud: Cloud) -> (String, String) {
    if looks_cut(&cloud.key) {
        return ("cut".into(), String::new());
    }
    let (tx, mut rx) = mpsc::unbounded_channel();
    let (_audio, audio_rx) = mpsc::channel(1);
    let (stop, stop_rx) = watch::channel(false);
    let task = tokio::spawn(run(cloud, audio_rx, stop_rx, Arc::new(move |e| { let _ = tx.send(e); })));
    let result = tokio::time::timeout(Duration::from_secs(20), async {
        while let Some(e) = rx.recv().await {
            match e {
                Event::Ready => return ("ok".to_string(), String::new()),
                Event::Failed(kind, detail) => return (kind, detail),
                _ => {}
            }
        }
        ("network".into(), String::new())
    }).await.unwrap_or(("network".into(), String::new()));
    let _ = stop.send(true);
    let _ = tokio::time::timeout(Duration::from_secs(1), task).await;
    result
}
