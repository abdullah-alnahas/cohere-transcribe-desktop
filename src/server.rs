//! `transcribe-server` backend (Spec 21).
//!
//! The pinned upstream zip ships `transcribe-server` beside the
//! `transcribe` CLI: an OpenAI-compatible HTTP API
//! (`POST /v1/audio/transcriptions`) that keeps the model loaded
//! between jobs and returns structured `verbose_json` (segments and,
//! with `timestamp_granularities[]=word`, per-word timestamps).
//! Protocol facts were probed against the real binary + Nano model
//! (see `codev/specs/21-server-backend.md`).
//!
//! `ServerTranscriber` owns at most one long-lived server child
//! (per model; killed on switch/drop), bound to 127.0.0.1 on a
//! free ephemeral port. `SwitchingTranscriber` delegates per call
//! between the CLI and server backends on a shared atomic flag so
//! the Settings toggle applies without restarting the worker.

use std::io::Read;
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::domain::{
    CancelToken, Capabilities, JobEvent, ModelSize, Segment, Stage, TranscribeError,
    TranscribeRequest, Transcriber, Transcript, Word,
};
use crate::store::ModelStore;

/// Startup budget for the server to load the model and accept TCP.
const STARTUP_TIMEOUT: Duration = Duration::from_secs(60);
const MULTIPART_BOUNDARY: &str = "----cohere-transcribe-desktop-boundary";

struct Running {
    model: ModelSize,
    child: Child,
    port: u16,
}

/// Persistent HTTP backend over `transcribe-server`.
pub struct ServerTranscriber {
    store: ModelStore,
    running: Mutex<Option<Running>>,
}

impl ServerTranscriber {
    pub fn new(store: ModelStore) -> Self {
        Self {
            store,
            running: Mutex::new(None),
        }
    }

    /// Spawn/reuse the server for `model`; returns its port.
    fn ensure_server(&self, model: ModelSize) -> Result<u16, TranscribeError> {
        let bin = self.store.server_binary_path();
        if !bin.is_file() {
            return Err(TranscribeError::BackendNotFound { path: bin });
        }
        let missing = self.store.missing_model_files(model);
        if !missing.is_empty() {
            return Err(TranscribeError::ModelMissing {
                dir: self.store.model_dir(model),
                missing,
            });
        }
        let mut guard = self.running.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(r) = guard.as_mut() {
            if r.model == model && matches!(r.child.try_wait(), Ok(None)) {
                return Ok(r.port);
            }
            // Wrong model or dead child: stop it before respawn.
            let _ = r.child.kill();
            let _ = r.child.wait();
            *guard = None;
        }
        let port = free_port()?;
        let mut cmd = Command::new(&bin);
        cmd.args([
            "-m",
            self.store.model_dir(model).to_string_lossy().as_ref(),
            "--host",
            "127.0.0.1",
            "-p",
            &port.to_string(),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            cmd.process_group(0);
            // PDEATHSIG (Spec 21 fix): the app can exit the process
            // before the worker thread drains Shutdown and drops us,
            // orphaning the server. Ask the kernel to SIGKILL the
            // child when this process dies; the getppid check closes
            // the fork/exec race (standard prctl pattern). The child
            // is spawned from the worker thread, whose death at
            // process exit is exactly the trigger we need.
            let parent_pid = std::process::id() as libc::pid_t;
            unsafe {
                cmd.pre_exec(move || {
                    if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) != 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                    if libc::getppid() != parent_pid {
                        return Err(std::io::Error::other("parent died before exec"));
                    }
                    Ok(())
                });
            }
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = cmd.spawn().map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                TranscribeError::BackendNotFound { path: bin.clone() }
            } else {
                TranscribeError::Io(format!("failed to spawn {}: {e}", bin.display()))
            }
        })?;
        // Poll for TCP accept until the startup budget expires or
        // the child dies (e.g. bad model dir).
        let addr: std::net::SocketAddr = ([127, 0, 0, 1], port).into();
        let deadline = Instant::now() + STARTUP_TIMEOUT;
        loop {
            if let Ok(Some(status)) = child.try_wait() {
                return Err(TranscribeError::BackendFailed {
                    exit: status.code(),
                    stderr_tail: format!(
                        "transcribe-server exited during startup (status {status})"
                    ),
                });
            }
            if TcpStream::connect_timeout(&addr, Duration::from_millis(250)).is_ok() {
                break;
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                return Err(TranscribeError::BackendFailed {
                    exit: None,
                    stderr_tail: "transcribe-server did not start within 60s".to_string(),
                });
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        *guard = Some(Running { model, child, port });
        Ok(port)
    }

    fn stop(&self) {
        if let Ok(mut guard) = self.running.try_lock() {
            if let Some(mut r) = guard.take() {
                let _ = r.child.kill();
                let _ = r.child.wait();
            }
        }
    }
}

impl Drop for ServerTranscriber {
    fn drop(&mut self) {
        self.stop();
    }
}

fn free_port() -> Result<u16, TranscribeError> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| TranscribeError::Io(format!("could not reserve a local port: {e}")))?;
    Ok(listener.local_addr()?.port())
}

impl Transcriber for ServerTranscriber {
    fn capabilities(&self) -> Capabilities {
        // Probe-verified (Spec 21): verbose_json segments and
        // per-word timestamps are real server output.
        Capabilities {
            word_timestamps: true,
            segments: true,
        }
    }

    fn check_ready(&self, model: ModelSize) -> Result<(), TranscribeError> {
        // Spawning warms the server + loads the model, so the first
        // job is not charged the load again.
        self.ensure_server(model)?;
        Ok(())
    }

    fn transcribe(
        &self,
        req: &TranscribeRequest,
        cancel: &CancelToken,
        emit: crate::domain::ProgressSink<'_>,
    ) -> Result<Transcript, TranscribeError> {
        if cancel.is_cancelled() {
            return Err(TranscribeError::Cancelled);
        }
        emit(JobEvent::Stage(Stage::LoadingModel(req.model)));
        let port = self.ensure_server(req.model)?;
        emit(JobEvent::Stage(Stage::Transcribing));
        let wav = std::fs::read(&req.wav_path)?;
        let url = format!("http://127.0.0.1:{port}/v1/audio/transcriptions");
        let fields: Vec<(&str, &str)> = {
            let mut v = vec![
                ("language", req.language.as_cli_arg()),
                ("response_format", "verbose_json"),
                ("transcript_mode", req.mode.as_cli_arg()),
            ];
            if req.word_timestamps {
                v.push(("timestamp_granularities[]", "word"));
            }
            v
        };
        let body = build_multipart(&fields, &wav);
        let resp = ureq::post(&url)
            .set(
                "Content-Type",
                &format!("multipart/form-data; boundary={MULTIPART_BOUNDARY}"),
            )
            .send(body.as_slice());
        let text = match resp {
            Ok(r) => r
                .into_string()
                .map_err(|e| TranscribeError::BackendFailed {
                    exit: None,
                    stderr_tail: format!("server response was not readable text: {e}"),
                })?,
            Err(ureq::Error::Status(code, r)) => {
                let mut msg = String::new();
                let _ = r.into_reader().read_to_string(&mut msg);
                return Err(TranscribeError::BackendFailed {
                    exit: None,
                    stderr_tail: format!("server returned HTTP {code}: {}", msg.trim()),
                });
            }
            Err(e) => {
                return Err(TranscribeError::BackendFailed {
                    exit: None,
                    stderr_tail: format!("server request failed: {e}"),
                });
            }
        };
        if cancel.is_cancelled() {
            return Err(TranscribeError::Cancelled);
        }
        let transcript = parse_server_response(&text, req.model)?;
        if transcript.text.trim().is_empty() {
            return Err(TranscribeError::InvalidOutput(
                "no speech detected: the model produced no transcript text \
                 (the file may contain no speech, or only music/tones)"
                    .to_string(),
            ));
        }
        emit(JobEvent::Stage(Stage::Done));
        Ok(transcript)
    }
}

/// Build a `multipart/form-data` body: text fields then the WAV file.
fn build_multipart(fields: &[(&str, &str)], wav: &[u8]) -> Vec<u8> {
    let mut body: Vec<u8> = Vec::with_capacity(wav.len() + 1024);
    for (name, value) in fields {
        body.extend_from_slice(
            format!("--{MULTIPART_BOUNDARY}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n")
                .as_bytes(),
        );
    }
    body.extend_from_slice(
        format!(
            "--{MULTIPART_BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"audio.wav\"\r\nContent-Type: audio/wav\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(wav);
    body.extend_from_slice(format!("\r\n--{MULTIPART_BOUNDARY}--\r\n").as_bytes());
    body
}

/// Map a `verbose_json` response body to a `Transcript`.
fn parse_server_response(body: &str, model: ModelSize) -> Result<Transcript, TranscribeError> {
    let root = parse_json(body).map_err(|e| TranscribeError::BackendFailed {
        exit: None,
        stderr_tail: format!("server response was not valid JSON: {e}"),
    })?;
    let fail = |what: &str| TranscribeError::BackendFailed {
        exit: None,
        stderr_tail: format!("server response missing {what}"),
    };
    let text = get(&root, "text")
        .and_then(as_str)
        .ok_or_else(|| fail("text"))?
        .to_string();
    let detected_language = get(&root, "language").and_then(as_str).map(str::to_string);
    let duration = get(&root, "duration")
        .and_then(as_f64)
        .map(Duration::from_secs_f64);

    let words: Option<Vec<Word>> = get(&root, "words").and_then(as_arr).map(|items| {
        items
            .iter()
            .filter_map(|w| {
                Some(Word {
                    text: as_str(get(w, "word")?)?.to_string(),
                    start: Duration::from_secs_f64(as_f64(get(w, "start")?)?),
                    end: Duration::from_secs_f64(as_f64(get(w, "end")?)?),
                    speaker: None,
                })
            })
            .collect()
    });

    let segments: Vec<Segment> = get(&root, "segments")
        .and_then(as_arr)
        .map(|items| {
            items
                .iter()
                .filter_map(|sg| {
                    let start = Duration::from_secs_f64(as_f64(get(sg, "start")?)?);
                    let end = Duration::from_secs_f64(as_f64(get(sg, "end")?)?);
                    let seg_text = as_str(get(sg, "text")?)?.to_string();
                    let seg_words = words
                        .as_ref()
                        .map(|ws| {
                            ws.iter()
                                .filter(|w| w.start >= start && w.start < end)
                                .cloned()
                                .collect()
                        })
                        .unwrap_or_default();
                    Some(Segment {
                        text: seg_text,
                        start,
                        end,
                        words: seg_words,
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    Ok(Transcript {
        text: text.trim().to_string(),
        detected_language,
        words,
        segments,
        model_used: model,
        duration,
    })
}

/// Per-call delegate between two backends on a shared flag
/// (Spec 21): `false` = `a` (CLI), `true` = `b` (server).
pub struct SwitchingTranscriber<A, B> {
    a: A,
    b: B,
    use_b: Arc<AtomicBool>,
}

impl<A, B> SwitchingTranscriber<A, B> {
    pub fn new(a: A, b: B, use_b: Arc<AtomicBool>) -> Self {
        Self { a, b, use_b }
    }

    fn server_mode(&self) -> bool {
        self.use_b.load(Ordering::Relaxed)
    }
}

impl<A: Transcriber, B: Transcriber> Transcriber for SwitchingTranscriber<A, B> {
    fn capabilities(&self) -> Capabilities {
        if self.server_mode() {
            self.b.capabilities()
        } else {
            self.a.capabilities()
        }
    }

    fn check_ready(&self, model: ModelSize) -> Result<(), TranscribeError> {
        if self.server_mode() {
            self.b.check_ready(model)
        } else {
            self.a.check_ready(model)
        }
    }

    fn transcribe(
        &self,
        req: &TranscribeRequest,
        cancel: &CancelToken,
        emit: crate::domain::ProgressSink<'_>,
    ) -> Result<Transcript, TranscribeError> {
        if self.server_mode() {
            self.b.transcribe(req, cancel, emit)
        } else {
            self.a.transcribe(req, cancel, emit)
        }
    }
}

// ---------------------------------------------------------------------------
// Minimal JSON parser (no serde in the tree). Supports the full JSON
// grammar needed for server responses: objects, arrays, strings with
// escapes (incl. \uXXXX surrogate pairs), numbers, booleans, null.
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

fn get<'a>(v: &'a Json, key: &str) -> Option<&'a Json> {
    match v {
        Json::Obj(pairs) => pairs.iter().find(|(k, _)| k == key).map(|(_, val)| val),
        _ => None,
    }
}

fn as_str(v: &Json) -> Option<&str> {
    match v {
        Json::Str(s) => Some(s),
        _ => None,
    }
}

fn as_f64(v: &Json) -> Option<f64> {
    match v {
        Json::Num(n) => Some(*n),
        _ => None,
    }
}

fn as_arr(v: &Json) -> Option<&[Json]> {
    match v {
        Json::Arr(items) => Some(items),
        _ => None,
    }
}

struct Parser<'a> {
    b: &'a [u8],
    i: usize,
}

fn parse_json(s: &str) -> Result<Json, String> {
    let mut p = Parser {
        b: s.as_bytes(),
        i: 0,
    };
    let v = p.value()?;
    p.ws();
    if p.i != p.b.len() {
        return Err(format!("trailing bytes at offset {}", p.i));
    }
    Ok(v)
}

impl Parser<'_> {
    fn ws(&mut self) {
        while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\t' | b'\n' | b'\r') {
            self.i += 1;
        }
    }

    fn peek(&mut self) -> Result<u8, String> {
        self.ws();
        self.b
            .get(self.i)
            .copied()
            .ok_or_else(|| "unexpected end".to_string())
    }

    fn value(&mut self) -> Result<Json, String> {
        match self.peek()? {
            b'{' => self.object(),
            b'[' => self.array(),
            b'"' => Ok(Json::Str(self.string()?)),
            b't' => self.lit("true", Json::Bool(true)),
            b'f' => self.lit("false", Json::Bool(false)),
            b'n' => self.lit("null", Json::Null),
            _ => self.number(),
        }
    }

    fn lit(&mut self, word: &str, v: Json) -> Result<Json, String> {
        if self.b[self.i..].starts_with(word.as_bytes()) {
            self.i += word.len();
            Ok(v)
        } else {
            Err(format!("invalid literal at offset {}", self.i))
        }
    }

    fn object(&mut self) -> Result<Json, String> {
        self.i += 1; // {
        let mut pairs = Vec::new();
        if self.peek()? == b'}' {
            self.i += 1;
            return Ok(Json::Obj(pairs));
        }
        loop {
            if self.peek()? != b'"' {
                return Err(format!("expected object key at offset {}", self.i));
            }
            let key = self.string()?;
            if self.peek()? != b':' {
                return Err(format!("expected ':' at offset {}", self.i));
            }
            self.i += 1;
            let val = self.value()?;
            pairs.push((key, val));
            match self.peek()? {
                b',' => self.i += 1,
                b'}' => {
                    self.i += 1;
                    return Ok(Json::Obj(pairs));
                }
                c => return Err(format!("unexpected byte {c} at offset {}", self.i)),
            }
        }
    }

    fn array(&mut self) -> Result<Json, String> {
        self.i += 1; // [
        let mut items = Vec::new();
        if self.peek()? == b']' {
            self.i += 1;
            return Ok(Json::Arr(items));
        }
        loop {
            items.push(self.value()?);
            match self.peek()? {
                b',' => self.i += 1,
                b']' => {
                    self.i += 1;
                    return Ok(Json::Arr(items));
                }
                c => return Err(format!("unexpected byte {c} at offset {}", self.i)),
            }
        }
    }

    fn hex4(&mut self) -> Result<u32, String> {
        let digits = self
            .b
            .get(self.i..self.i + 4)
            .ok_or("truncated \\u escape")?;
        let text = std::str::from_utf8(digits).map_err(|_| "bad \\u escape")?;
        let v = u32::from_str_radix(text, 16).map_err(|_| "bad \\u escape".to_string())?;
        self.i += 4;
        Ok(v)
    }

    fn string(&mut self) -> Result<String, String> {
        self.i += 1; // opening quote
        let mut out = String::new();
        loop {
            let c = *self.b.get(self.i).ok_or("unterminated string")?;
            match c {
                b'"' => {
                    self.i += 1;
                    return Ok(out);
                }
                b'\\' => {
                    self.i += 1;
                    let e = *self.b.get(self.i).ok_or("unterminated escape")?;
                    self.i += 1;
                    match e {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000C}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let hi = self.hex4()?;
                            if (0xD800..0xDC00).contains(&hi)
                                && self.b.get(self.i) == Some(&b'\\')
                                && self.b.get(self.i + 1) == Some(&b'u')
                            {
                                self.i += 2;
                                let lo = self.hex4()?;
                                let cp = 0x10000 + ((hi - 0xD800) << 10) + (lo - 0xDC00);
                                out.push(char::from_u32(cp).ok_or("bad surrogate pair")?);
                            } else {
                                out.push(char::from_u32(hi).ok_or("bad \\u escape")?);
                            }
                        }
                        _ => return Err(format!("invalid escape at offset {}", self.i)),
                    }
                }
                _ => {
                    // Copy one UTF-8 char verbatim.
                    let rest = std::str::from_utf8(&self.b[self.i..])
                        .map_err(|_| "invalid utf-8 in string")?;
                    let ch = rest.chars().next().ok_or("unterminated string")?;
                    out.push(ch);
                    self.i += ch.len_utf8();
                }
            }
        }
    }

    fn number(&mut self) -> Result<Json, String> {
        let start = self.i;
        while self.i < self.b.len()
            && matches!(
                self.b[self.i],
                b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E'
            )
        {
            self.i += 1;
        }
        let text = std::str::from_utf8(&self.b[start..self.i]).map_err(|_| "bad number")?;
        text.parse::<f64>()
            .map(Json::Num)
            .map_err(|_| format!("bad number {text:?}"))
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::domain::{Language, TranscribeError};

    const VERBOSE: &str = r#"{"task":"transcribe","language":"en","duration":4.16,"text":"The quick brown fox.","segments":[{"id":0,"start":0.0,"end":4.16,"text":"The quick brown fox."}],"words":[{"word":"The","start":0.41,"end":0.52},{"word":"quick","start":0.52,"end":0.94}]}"#;

    #[test]
    fn parses_verbose_probe_shape() {
        let t = parse_server_response(VERBOSE, ModelSize::Nano).unwrap();
        assert_eq!(t.text, "The quick brown fox.");
        assert_eq!(t.detected_language.as_deref(), Some("en"));
        assert_eq!(t.segments.len(), 1);
        assert_eq!(t.segments[0].words.len(), 2);
        let words = t.words.expect("words");
        assert_eq!(words[1].text, "quick");
        assert!((words[1].start.as_secs_f64() - 0.52).abs() < 1e-9);
    }

    #[test]
    fn parses_unicode_escapes_and_surrogate_pairs() {
        let body = r#"{"text":"caf\u00e9 \ud83d\ude00 \u0645\u0631\u062d\u0628\u0627"}"#;
        let t = parse_server_response(body, ModelSize::Nano).unwrap();
        assert_eq!(t.text, "café 😀 مرحبا");
        assert!(t.words.is_none());
        assert!(t.segments.is_empty());
    }

    #[test]
    fn malformed_json_errors_without_panic() {
        for bad in [
            "",
            "{",
            "{\"text\":}",
            "[1,2",
            "{\"text\":\"x\"}junk",
            "\"unterminated",
        ] {
            match parse_server_response(bad, ModelSize::Nano) {
                Err(TranscribeError::BackendFailed { .. }) => {}
                other => panic!("{bad:?} => {other:?}"),
            }
        }
    }

    #[test]
    fn missing_text_field_is_an_error() {
        assert!(parse_server_response(r#"{"segments":[]}"#, ModelSize::Nano).is_err());
    }

    #[test]
    fn multipart_carries_fields_and_wav_verbatim() {
        let body = build_multipart(
            &[("language", "ar"), ("response_format", "verbose_json")],
            b"RIFFfake-wav-bytes",
        );
        let text = String::from_utf8_lossy(&body);
        assert!(text.contains("name=\"language\"\r\n\r\nar\r\n"), "{text}");
        assert!(
            text.contains("name=\"file\"; filename=\"audio.wav\""),
            "{text}"
        );
        assert!(text.contains("RIFFfake-wav-bytes"), "{text}");
        assert!(
            text.ends_with(&format!("--{MULTIPART_BOUNDARY}--\r\n")),
            "{text}"
        );
    }

    #[test]
    fn free_port_is_bindable_range() {
        let p = free_port().unwrap();
        assert!(p > 0);
    }

    struct FakeOk(&'static str);
    impl Transcriber for FakeOk {
        fn capabilities(&self) -> Capabilities {
            Capabilities {
                word_timestamps: self.0 == "server",
                segments: self.0 == "server",
            }
        }
        fn check_ready(&self, _model: ModelSize) -> Result<(), TranscribeError> {
            Ok(())
        }
        fn transcribe(
            &self,
            req: &TranscribeRequest,
            _cancel: &CancelToken,
            _emit: crate::domain::ProgressSink<'_>,
        ) -> Result<Transcript, TranscribeError> {
            Ok(Transcript::plain(self.0.to_string(), req.model))
        }
    }

    #[test]
    fn switching_delegate_routes_and_reports_caps_by_flag() {
        let flag = Arc::new(AtomicBool::new(false));
        let sw = SwitchingTranscriber::new(FakeOk("cli"), FakeOk("server"), flag.clone());
        assert!(!sw.capabilities().segments);
        flag.store(true, Ordering::Relaxed);
        assert!(sw.capabilities().segments);
        let req = TranscribeRequest {
            media_path: PathBuf::from("a.wav"),
            wav_path: PathBuf::from("a.wav"),
            model: ModelSize::Nano,
            language: Language::Auto,
            mode: crate::domain::TranscriptMode::Verbatim,
            word_timestamps: false,
        };
        let out = sw
            .transcribe(&req, &CancelToken::new(), &mut |_| {})
            .unwrap();
        assert_eq!(out.text, "server");
    }
}
