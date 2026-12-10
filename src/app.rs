//! egui application: a thin view over the persistent job worker.
//! All behaviour lives in `store`/`runner`/`render`/`download`; this
//! module only collects inputs, issues worker commands, and renders
//! the worker's event stream. No readiness probe or transcription ever
//! runs on the GUI thread (Spec 2 AC3/AC7).

use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;

use cohere_transcribe_desktop::cli::CliTranscriber;
use cohere_transcribe_desktop::domain::{
    CancelToken, Capabilities, JobId, Language, MediaPreparer, ModelSize, Stage, TranscribeError,
    Transcriber, Transcript, TranscriptMode,
};
use cohere_transcribe_desktop::download::{run_download, DownloadEvent};
use cohere_transcribe_desktop::ffmpeg::FfmpegMediaPreparer;
use cohere_transcribe_desktop::mock::{FakeMediaPreparer, MockTranscriber};
use cohere_transcribe_desktop::render::{render_srt, render_txt, render_vtt};
use cohere_transcribe_desktop::runner::{JobSpec, WorkerDrain, WorkerEvent, WorkerHandle};
use cohere_transcribe_desktop::store::{model_spec, ModelStore};
use cohere_transcribe_desktop::textshape::shape_for_display;

const MEDIA_EXTENSIONS: [&str; 13] = [
    "mp4", "mkv", "webm", "mov", "avi", "m4v", "mp3", "wav", "flac", "ogg", "m4a", "aac", "opus",
];

/// Audio-only inputs (Spec 7): ffmpeg normalises them to 16 kHz mono WAV,
/// so no video stream is needed. Kept separate for the file-dialog filter.
const AUDIO_EXTENSIONS: [&str; 7] = ["mp3", "wav", "flac", "ogg", "m4a", "aac", "opus"];

// ---------------------------------------------------------------------------
// Spec 3 design system: warm friendly light (see PRODUCT.md / DESIGN.md).
// One restrained accent (amber), cream ground, white cards, generous radii
// and spacing. Every text/background pairing here is contrast-tested (AC1).
// ---------------------------------------------------------------------------

pub const CREAM: egui::Color32 = egui::Color32::from_rgb(0xFA, 0xF4, 0xEA);
pub const CARD: egui::Color32 = egui::Color32::from_rgb(0xFF, 0xFF, 0xFF);
pub const CARD_HOVER: egui::Color32 = egui::Color32::from_rgb(0xFB, 0xF3, 0xE4);
pub const AMBER: egui::Color32 = egui::Color32::from_rgb(0xB4, 0x53, 0x09);
pub const AMBER_DARK: egui::Color32 = egui::Color32::from_rgb(0x92, 0x40, 0x0E);
pub const AMBER_TINT: egui::Color32 = egui::Color32::from_rgb(0xF3, 0xD9, 0xB8);
pub const INK: egui::Color32 = egui::Color32::from_rgb(0x29, 0x20, 0x18);
pub const MUTED: egui::Color32 = egui::Color32::from_rgb(0x6F, 0x5F, 0x4C);
pub const BORDER: egui::Color32 = egui::Color32::from_rgb(0xE3, 0xD5, 0xBE);
pub const ERROR_TEXT: egui::Color32 = egui::Color32::from_rgb(0xB3, 0x26, 0x1E);
pub const OK_TEXT: egui::Color32 = egui::Color32::from_rgb(0x27, 0x63, 0x2A);

fn round(r: f32) -> egui::Rounding {
    egui::Rounding::same(r)
}

/// Font definitions for the whole UI (Spec 10): Readex Pro for Latin,
/// IBM Plex Sans Arabic for Arabic glyphs and presentation forms.
/// Starts from egui's defaults so the bundled fonts stay as a last-resort
/// fallback. Pure/testable — `apply_theme` installs the result.
pub fn build_font_definitions() -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "readex".to_owned(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/ReadexPro-Regular.ttf")),
    );
    fonts.font_data.insert(
        "readex-medium".to_owned(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/ReadexPro-Medium.ttf")),
    );
    fonts.font_data.insert(
        "readex-bold".to_owned(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/ReadexPro-Bold.ttf")),
    );
    fonts.font_data.insert(
        "plex-arabic".to_owned(),
        egui::FontData::from_static(include_bytes!(
            "../assets/fonts/IBMPlexSansArabic-Regular.ttf"
        )),
    );

    // Capture egui's default fallback lists before replacing them.
    let proportional_defaults = fonts
        .families
        .get(&egui::FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let monospace_defaults = fonts
        .families
        .get(&egui::FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();

    let mut proportional = vec!["readex".to_owned(), "plex-arabic".to_owned()];
    proportional.extend(proportional_defaults.iter().cloned());
    fonts
        .families
        .insert(egui::FontFamily::Proportional, proportional);

    let mut monospace = vec!["plex-arabic".to_owned()];
    monospace.extend(monospace_defaults);
    fonts
        .families
        .insert(egui::FontFamily::Monospace, monospace);

    let mut bold = vec!["readex-bold".to_owned(), "plex-arabic".to_owned()];
    bold.extend(proportional_defaults.iter().cloned());
    fonts
        .families
        .insert(egui::FontFamily::Name("readex-bold".into()), bold);

    let mut medium = vec!["readex-medium".to_owned(), "plex-arabic".to_owned()];
    medium.extend(proportional_defaults.iter().cloned());
    fonts
        .families
        .insert(egui::FontFamily::Name("readex-medium".into()), medium);

    fonts
}

/// Apply the Spec 3 warm-light theme. Called once from `main` with the
/// creation context; pure view styling, no behaviour lives here.
pub fn apply_theme(ctx: &egui::Context) {
    let mut style = egui::Style::default();
    let mut v = egui::Visuals::light();
    v.panel_fill = CREAM;
    v.window_fill = CARD;
    v.extreme_bg_color = CARD;
    v.faint_bg_color = egui::Color32::from_rgb(0xF3, 0xEA, 0xD9);
    v.code_bg_color = CARD_HOVER;
    v.hyperlink_color = AMBER;
    v.error_fg_color = ERROR_TEXT;
    v.warn_fg_color = AMBER_DARK;
    v.selection.bg_fill = AMBER_TINT;
    v.selection.stroke = egui::Stroke::new(1.0_f32, INK);
    v.window_rounding = round(12.0);
    v.window_stroke = egui::Stroke::new(1.0_f32, BORDER);
    v.menu_rounding = round(10.0);

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = egui::Color32::TRANSPARENT;
    w.noninteractive.weak_bg_fill = CARD;
    w.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, BORDER);
    w.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, INK);
    w.noninteractive.rounding = round(10.0);

    w.inactive.bg_fill = CARD;
    w.inactive.weak_bg_fill = CARD;
    w.inactive.bg_stroke = egui::Stroke::new(1.0_f32, BORDER);
    w.inactive.fg_stroke = egui::Stroke::new(1.0_f32, INK);
    w.inactive.rounding = round(10.0);

    w.hovered.bg_fill = CARD_HOVER;
    w.hovered.weak_bg_fill = CARD_HOVER;
    w.hovered.bg_stroke = egui::Stroke::new(1.0_f32, AMBER);
    w.hovered.fg_stroke = egui::Stroke::new(1.0_f32, INK);
    w.hovered.rounding = round(10.0);

    w.active.bg_fill = AMBER_TINT;
    w.active.weak_bg_fill = AMBER_TINT;
    w.active.bg_stroke = egui::Stroke::new(1.0_f32, AMBER_DARK);
    w.active.fg_stroke = egui::Stroke::new(1.0_f32, INK);
    w.active.rounding = round(10.0);

    w.open.bg_fill = CARD_HOVER;
    w.open.weak_bg_fill = CARD_HOVER;
    w.open.bg_stroke = egui::Stroke::new(1.0_f32, AMBER);
    w.open.fg_stroke = egui::Stroke::new(1.0_f32, INK);
    w.open.rounding = round(10.0);

    style.visuals = v;

    // Generous, friendly spacing (Spec 3): roomier than egui defaults so
    // controls are easy to hit and groups read at a glance.
    style.spacing.item_spacing = egui::vec2(10.0, 10.0);
    style.spacing.button_padding = egui::vec2(16.0, 9.0);
    style.spacing.window_margin = egui::Margin::same(18.0);
    style.spacing.indent = 18.0;
    style.spacing.interact_size.y = 30.0;
    style.spacing.combo_width = 180.0;

    // Type scale (Spec 10): Readex Pro faces embedded under assets/fonts/,
    // IBM Plex Sans Arabic as fallback for Arabic glyphs/presentation forms.
    // A calm 15px body, a clear 22px heading, small print kept readable.
    style.text_styles.insert(
        egui::TextStyle::Heading,
        egui::FontId::new(22.0, egui::FontFamily::Name("readex-bold".into())),
    );
    style.text_styles.insert(
        egui::TextStyle::Body,
        egui::FontId::new(15.0, egui::FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Button,
        egui::FontId::new(15.0, egui::FontFamily::Name("readex-medium".into())),
    );
    style.text_styles.insert(
        egui::TextStyle::Small,
        egui::FontId::new(12.5, egui::FontFamily::Proportional),
    );

    // The AC1 contrast gate also guards at runtime (debug builds): if a
    // future palette tweak breaks AA, it fails loudly here, not silently.
    debug_assert!(contrast_ratio(INK, CREAM) >= 4.5);
    debug_assert!(contrast_ratio(MUTED, CREAM) >= 4.5);
    debug_assert!(contrast_ratio(egui::Color32::WHITE, AMBER) >= 4.5);

    ctx.set_fonts(build_font_definitions());
    ctx.set_style(style);
}

/// WCAG 2.x relative luminance of an sRGB colour.
fn relative_luminance(c: egui::Color32) -> f64 {
    fn lin(v: u8) -> f64 {
        let s = f64::from(v) / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
}

/// WCAG contrast ratio between two colours (1.0 = identical, 21.0 = black/white).
pub fn contrast_ratio(a: egui::Color32, b: egui::Color32) -> f64 {
    let (l1, l2) = (relative_luminance(a), relative_luminance(b));
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

#[derive(Clone)]
enum RunState {
    Idle,
    Running {
        cancel: CancelToken,
        stage: Option<Stage>,
    },
}

/// A finished job: the transcript plus the *exact* media file it was
/// transcribed from. Save always targets this source, never whatever the
/// user has typed into the path field since.
struct CompletedJob {
    source: PathBuf,
    transcript: Transcript,
}

pub struct App {
    store: ModelStore,
    worker: WorkerHandle,
    worker_dead: bool,
    mock_mode: bool,

    /// Single source of truth for the media to transcribe. Browse and
    /// drag-and-drop write into it; user edits always win (Spec 2 AC1).
    path_text: String,
    model: ModelSize,
    /// `"auto"` or a language code.
    lang_code: String,
    mode: TranscriptMode,
    word_timestamps: bool,
    capabilities: Capabilities,

    state: RunState,
    /// Monotonic job ids; `current_job` filters out stale events.
    next_job_id: u64,
    current_job: Option<JobId>,
    /// Readiness for `ready.0`; `None` (or a different model) = checking.
    ready: Option<(ModelSize, Result<(), TranscribeError>)>,
    dl_rx: Option<std::sync::mpsc::Receiver<DownloadEvent>>,
    dl_cancel: Option<CancelToken>,
    logs: Vec<String>,
    completed: Option<CompletedJob>,
    /// Source of the job currently running; becomes `CompletedJob.source`.
    pending_source: Option<PathBuf>,
    /// Set when a job completes so the panel can scroll the result
    /// card into view exactly once.
    result_just_shown: bool,
    /// Output path a second Save click would overwrite (confirmation).
    confirm_target: Option<PathBuf>,
    notice: Option<String>,
    error: Option<String>,
    /// Transcript fragments received so far for the running job
    /// (Spec 9 live panel); cleared when a job starts/ends.
    live_transcript: String,
    /// When the running job started (elapsed shown by the progress bar).
    job_started: Option<Instant>,
    /// Media duration in seconds, parsed from ffmpeg's `Duration:` log
    /// line during extraction (Spec 11); drives the remaining-time
    /// estimate. Cleared when a job starts/ends.
    current_duration: Option<f64>,
    /// Model the running job was started with, for the estimate rate.
    job_model: Option<ModelSize>,
}

impl App {
    pub fn new() -> Self {
        let store = ModelStore::new();
        let mock_mode = std::env::var("COHERE_TRANSCRIBE_MOCK").is_ok_and(|v| v == "1");
        // Screenshot/demo aid (Spec 10 AC3): override the mock transcript
        // and its pacing via env, so Arabic can be eyeballed in the GUI
        // without a model. Unset = canned text, 30ms.
        let mock_text = std::env::var("COHERE_TRANSCRIBE_MOCK_TEXT").ok();
        let mock_delay_ms: Option<u64> = std::env::var("COHERE_TRANSCRIBE_MOCK_DELAY_MS")
            .ok()
            .and_then(|v| v.parse().ok());
        // The factory runs inside the worker thread (Spec 2 AC7): the
        // GUI never owns a backend instance.
        let factory_store = store.clone();
        let worker = WorkerHandle::spawn(move || {
            if mock_mode {
                let preparer: Arc<dyn MediaPreparer> = Arc::new(FakeMediaPreparer);
                let mut mock = MockTranscriber::default();
                if let Some(text) = mock_text {
                    mock.text = text;
                }
                if let Some(ms) = mock_delay_ms {
                    mock.delay = std::time::Duration::from_millis(ms);
                }
                let transcriber: Arc<dyn Transcriber> = Arc::new(mock);
                (preparer, transcriber)
            } else {
                let preparer: Arc<dyn MediaPreparer> =
                    Arc::new(FfmpegMediaPreparer::from_store(&factory_store));
                let transcriber: Arc<dyn Transcriber> =
                    Arc::new(CliTranscriber::new(factory_store.clone()));
                (preparer, transcriber)
            }
        });
        let mut app = Self {
            store,
            worker,
            worker_dead: false,
            mock_mode,
            path_text: String::new(),
            model: ModelSize::default(),
            lang_code: "auto".to_string(),
            mode: TranscriptMode::default(),
            word_timestamps: false,
            capabilities: Capabilities::default(),
            state: RunState::Idle,
            next_job_id: 0,
            current_job: None,
            ready: None,
            dl_rx: None,
            dl_cancel: None,
            logs: Vec::new(),
            completed: None,
            pending_source: None,
            result_just_shown: false,
            confirm_target: None,
            notice: None,
            error: None,
            live_transcript: String::new(),
            job_started: None,
            current_duration: None,
            job_model: None,
        };
        app.refresh_ready();
        app.worker.capabilities();
        app
    }

    /// Ask the worker to re-check readiness for the selected model.
    /// Runs off the GUI thread; the result arrives as a `Ready` event.
    fn refresh_ready(&mut self) {
        self.ready = None;
        self.worker.check_ready(self.model);
    }

    fn ready_pending(&self) -> bool {
        !matches!(&self.ready, Some((m, _)) if *m == self.model)
    }

    fn ready_ok(&self) -> bool {
        matches!(&self.ready, Some((m, Ok(()))) if *m == self.model)
    }

    fn selected_media(&self) -> Option<PathBuf> {
        effective_source(&self.path_text)
    }

    fn is_running(&self) -> bool {
        matches!(self.state, RunState::Running { .. })
    }

    fn is_downloading(&self) -> bool {
        self.dl_rx.is_some()
    }

    fn is_busy(&self) -> bool {
        self.is_running() || self.is_downloading()
    }

    fn start_job(&mut self) {
        let Some(media) = self.selected_media() else {
            self.error = Some("Choose a video or audio file first.".to_string());
            self.notice = None;
            return;
        };
        if !self.ready_ok() {
            self.refresh_ready();
            self.notice = Some("Checking readiness first…".to_string());
            self.error = None;
            return;
        }
        let language = if self.lang_code == "auto" {
            Language::Auto
        } else {
            Language::Code(self.lang_code.clone())
        };
        self.pending_source = Some(media.clone());
        let spec = JobSpec {
            media_path: media,
            model: self.model,
            language,
            mode: self.mode,
            word_timestamps: self.word_timestamps && self.capabilities.word_timestamps,
        };
        self.next_job_id += 1;
        let job_id = JobId(self.next_job_id);
        self.current_job = Some(job_id);
        let cancel = CancelToken::new();
        self.worker.transcribe(job_id, spec, cancel.clone());
        self.state = RunState::Running {
            cancel,
            stage: Some(Stage::ExtractingAudio),
        };
        self.live_transcript.clear();
        self.job_started = Some(Instant::now());
        self.job_model = Some(self.model);
        self.current_duration = None;
        self.logs.clear();
        self.completed = None;
        self.confirm_target = None;
        self.notice = None;
        self.error = None;
    }

    fn cancel_job(&mut self) {
        if let RunState::Running { cancel, .. } = &self.state {
            cancel.cancel();
        }
    }

    fn start_download(&mut self) {
        if self.is_downloading() || self.mock_mode {
            return;
        }
        let (tx, rx) = channel();
        let cancel = CancelToken::new();
        let worker_cancel = cancel.clone();
        let store = self.store.clone();
        let model = self.model;
        std::thread::spawn(move || {
            run_download(store, model, worker_cancel, tx);
        });
        self.dl_rx = Some(rx);
        self.dl_cancel = Some(cancel);
        self.logs.clear();
        self.error = None;
        self.notice = Some(format!(
            "Downloading missing pieces ({} model)…",
            model.dir_name()
        ));
    }

    fn drain_downloads(&mut self) {
        let events: Vec<DownloadEvent> = match &self.dl_rx {
            Some(rx) => rx.try_iter().collect(),
            None => return,
        };
        let mut done = false;
        for event in events {
            match event {
                DownloadEvent::Log(line) => self.logs.push(line),
                DownloadEvent::Done(Ok(())) => {
                    self.notice = Some("Download complete — ready to transcribe.".to_string());
                    self.error = None;
                    done = true;
                }
                DownloadEvent::Done(Err(TranscribeError::Cancelled)) => {
                    self.notice = Some("Download cancelled.".to_string());
                    done = true;
                }
                DownloadEvent::Done(Err(e)) => {
                    self.error = Some(format!("Download failed: {e}"));
                    done = true;
                }
            }
        }
        if done {
            self.dl_rx = None;
            self.dl_cancel = None;
            self.refresh_ready();
        }
    }

    fn drain_worker(&mut self) {
        if self.worker_dead {
            return;
        }
        let events = match self.worker.try_drain() {
            WorkerDrain::Events(events) => events,
            WorkerDrain::Disconnected(_partial) => {
                // Worker thread died (Spec 2 AC3): never wedge in
                // "Running" — reset to Idle with a visible error.
                self.worker_dead = true;
                if self.is_running() {
                    self.state = RunState::Idle;
                    self.current_job = None;
                    self.pending_source = None;
                    self.live_transcript.clear();
                    self.job_started = None;
                    self.current_duration = None;
                    self.job_model = None;
                    self.error = Some(
                        "The transcription worker exited unexpectedly. Restart the app."
                            .to_string(),
                    );
                    self.notice = None;
                }
                if self.ready_pending() {
                    self.ready = Some((
                        self.model,
                        Err(TranscribeError::Io(
                            "worker exited during readiness check".to_string(),
                        )),
                    ));
                }
                return;
            }
        };
        for event in events {
            match event {
                WorkerEvent::Stage { job_id, stage } => {
                    if Some(job_id) == self.current_job {
                        if let RunState::Running { stage: s, .. } = &mut self.state {
                            *s = Some(stage);
                        }
                    }
                }
                WorkerEvent::Log { job_id, line } => {
                    if Some(job_id) == self.current_job {
                        // First Duration: line wins (Spec 11): it feeds
                        // the remaining-time estimate for this job.
                        if self.current_duration.is_none() {
                            self.current_duration = parse_ffmpeg_duration(&line);
                        }
                        self.logs.push(line);
                        if self.logs.len() > 500 {
                            let overflow = self.logs.len() - 500;
                            self.logs.drain(0..overflow);
                        }
                    }
                }
                WorkerEvent::TranscriptChunk { job_id, text } => {
                    if Some(job_id) == self.current_job {
                        self.live_transcript.push_str(&text);
                        // Bound the preview (a very long recording must
                        // not grow it without limit); the run's final
                        // Transcript is unaffected.
                        if self.live_transcript.len() > 200_000 {
                            let mut drop = self.live_transcript.len() - 100_000;
                            while !self.live_transcript.is_char_boundary(drop) {
                                drop += 1;
                            }
                            self.live_transcript.drain(..drop);
                        }
                    }
                }
                WorkerEvent::Completed { job_id, result } => {
                    if Some(job_id) != self.current_job {
                        continue;
                    }
                    self.current_job = None;
                    match result {
                        Ok(transcript) => {
                            if let Some(source) = self.pending_source.take() {
                                self.completed = Some(CompletedJob { source, transcript });
                                self.result_just_shown = true;
                            }
                            self.confirm_target = None;
                        }
                        Err(TranscribeError::Cancelled) => {
                            self.notice = Some("Cancelled.".to_string());
                            self.pending_source = None;
                        }
                        Err(e) => {
                            self.error = Some(e.to_string());
                            self.notice = None;
                            self.pending_source = None;
                        }
                    }
                    self.state = RunState::Idle;
                    // The result card (authoritative) replaces the live
                    // preview on success; on error/cancel the preview
                    // is stale, so drop it too.
                    self.live_transcript.clear();
                    self.job_started = None;
                    self.current_duration = None;
                    self.job_model = None;
                }
                WorkerEvent::Ready { model, result } => {
                    if model == self.model {
                        self.ready = Some((model, result));
                    }
                }
                WorkerEvent::Capabilities(caps) => {
                    self.capabilities = caps;
                    if !caps.word_timestamps {
                        self.word_timestamps = false;
                    }
                }
            }
        }
    }

    /// Open the media file picker and put the choice into the path
    /// field — the single source of truth (see `effective_source`).
    fn browse_for_file(&mut self) {
        let picked = rfd::FileDialog::new()
            .add_filter("Audio and video", &MEDIA_EXTENSIONS)
            .add_filter("Audio files only", &AUDIO_EXTENSIONS)
            .pick_file();
        match picked {
            Some(p) => {
                self.path_text = p.to_string_lossy().to_string();
                self.notice = None;
            }
            None => {
                self.notice =
                    Some("No file chosen. You can also drop a file onto this window.".to_string());
                self.error = None;
            }
        }
    }

    /// Save the completed job in `ext` format next to *its own* source
    /// file. Existing target requires a confirming second click.
    fn save_completed(&mut self, ext: &str) {
        let Some(done) = &self.completed else { return };
        let target = dest_for(&done.source, ext);
        let confirmed = self.confirm_target.as_deref() == Some(target.as_path());
        match save_decision(&target, confirmed) {
            SaveDecision::NeedsConfirm => {
                self.confirm_target = Some(target.clone());
                self.notice = Some(format!(
                    "{} already exists — click Save again to overwrite it.",
                    target.display()
                ));
                self.error = None;
            }
            SaveDecision::Write => {
                let body = match ext {
                    "srt" => render_srt(&done.transcript),
                    "vtt" => render_vtt(&done.transcript),
                    _ => render_txt(&done.transcript),
                };
                match std::fs::write(&target, body) {
                    Ok(()) => {
                        self.confirm_target = None;
                        self.notice = Some(format!("Saved .{ext} to {}", target.display()));
                        self.error = None;
                    }
                    Err(e) => {
                        self.error = Some(format!("Could not save {}: {e}", target.display()));
                        self.notice = None;
                    }
                }
            }
        }
    }

    fn save_label(&self, ext: &str) -> String {
        let armed = match (&self.completed, &self.confirm_target) {
            (Some(done), Some(target)) => target == &dest_for(&done.source, ext),
            _ => false,
        };
        if armed {
            format!("Click again to overwrite .{ext}!")
        } else {
            format!("Save .{ext}")
        }
    }

    /// Why the Transcribe button is unavailable, shown as a hover hint
    /// so a greyed-out button never leaves the user guessing (Spec 3).
    fn disabled_reason(&self) -> &'static str {
        if self.is_busy() {
            "Please wait for the current task to finish."
        } else if !self.ready_ok() {
            "Fix the problem shown above to enable transcription."
        } else {
            "Choose a file in Step 1 first."
        }
    }
}

/// The media path the user currently means: simply the (trimmed) path field.
/// There is no second, shadowing "picked" path — edits always win.
fn effective_source(path_text: &str) -> Option<PathBuf> {
    let text = path_text.trim();
    if text.is_empty() {
        None
    } else {
        Some(PathBuf::from(text))
    }
}

/// Output path for a completed job: same stem as its source, new extension.
fn dest_for(source: &Path, ext: &str) -> PathBuf {
    source.with_extension(ext)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SaveDecision {
    Write,
    NeedsConfirm,
}

fn save_decision(dest: &Path, confirmed: bool) -> SaveDecision {
    if dest.exists() && !confirmed {
        SaveDecision::NeedsConfirm
    } else {
        SaveDecision::Write
    }
}

/// Whether the in-app download can plausibly repair this error. A broken
/// external tool (ffmpeg) cannot be fixed by downloading our artifacts.
fn repairable_by_download(err: &TranscribeError) -> bool {
    matches!(
        err,
        TranscribeError::BackendNotFound { .. }
            | TranscribeError::ModelMissing { .. }
            | TranscribeError::BackendFailed { .. }
    )
}

/// Download size + approximate RAM cost of a model, from the pinned
/// manifest (Spec 2 AC9: the Full model's cost is visible before the
/// user commits to a 4.3 GB download).
fn model_cost_text(size: ModelSize) -> String {
    let total: u64 = model_spec(size).files.iter().map(|f| f.size).sum();
    let gb = total as f64 / 1_000_000_000.0;
    let ram = match size {
        ModelSize::Nano => "~4 GB RAM",
        ModelSize::Full => "~13 GB RAM",
    };
    format!("{gb:.1} GB download · {ram}")
}

impl eframe::App for App {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // Window closing (Spec 2 AC3): cancel in-flight work instead of
        // orphaning child processes, then ask the worker to stop.
        self.cancel_job();
        if let Some(c) = &self.dl_cancel {
            c.cancel();
        }
        self.worker.shutdown();
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Drag-and-drop a media file anywhere onto the window.
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if let Some(first) = dropped.into_iter().next() {
            self.path_text = first.to_string_lossy().to_string();
        }
        // While a file hovers over the window, warm the background so
        // the drop target reads clearly (Spec 3 motion/a11y phase).
        let hovering_file = ctx.input(|i| !i.raw.hovered_files.is_empty());

        self.drain_worker();
        self.drain_downloads();
        if self.is_busy() || self.ready_pending() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }

        let panel_fill = if hovering_file { CARD_HOVER } else { CREAM };
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(panel_fill))
            .show(ctx, |ui| {
                let busy = self.is_busy();
                // The whole page scrolls as one: at the minimum window
                // height every step stays reachable (Spec 3 fix batch).
                egui::ScrollArea::vertical()
                    .id_salt("main")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // --- Header: say what this is in one friendly sentence ---
                        ui.label(
                            egui::RichText::new("Turn a recording into text")
                                .text_style(egui::TextStyle::Heading)
                                .color(INK),
                        );
                        ui.colored_label(
                            MUTED,
                            "Works entirely on your computer — nothing is uploaded.",
                        );
                        if self.mock_mode {
                            ui.colored_label(
                                AMBER_DARK,
                                "Mock mode is on (COHERE_TRANSCRIBE_MOCK=1): results are fake, \
                     no real transcription happens.",
                            );
                        }
                        ui.add_space(16.0);

                        // --- Step 1: choose the file (hero) ---
                        ui.label(step_title("1 · Choose a file"));
                        ui.add_space(6.0);
                        card_frame().show(ui, |ui| {
                            ui.allocate_space(egui::vec2(ui.available_width(), 0.0));
                            match self.selected_media() {
                                Some(path) => {
                                    let name = path
                                        .file_name()
                                        .map(|n| n.to_string_lossy().into_owned())
                                        .unwrap_or_else(|| path.display().to_string());
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.label(
                                                egui::RichText::new(name).size(18.0).color(INK),
                                            );
                                            ui.colored_label(MUTED, path.display().to_string());
                                        });
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui
                                                    .add_enabled(
                                                        !busy,
                                                        egui::Button::new("Change…"),
                                                    )
                                                    .clicked()
                                                {
                                                    self.browse_for_file();
                                                }
                                            },
                                        );
                                    });
                                }
                                None => {
                                    ui.vertical_centered(|ui| {
                                        ui.add_space(10.0);
                                        ui.label(
                                            egui::RichText::new("Drop a video or audio file here")
                                                .size(18.0)
                                                .color(INK),
                                        );
                                        ui.add_space(2.0);
                                        ui.colored_label(MUTED, "or");
                                        ui.add_space(6.0);
                                        if ui
                                            .add_enabled(!busy, egui::Button::new("Choose a file…"))
                                            .clicked()
                                        {
                                            self.browse_for_file();
                                        }
                                        ui.add_space(10.0);
                                    });
                                }
                            }
                            ui.add_space(10.0);
                            ui.colored_label(MUTED, "Or type or paste a path:");
                            ui.add_enabled(
                                !busy,
                                egui::TextEdit::singleline(&mut self.path_text)
                                    .desired_width(f32::INFINITY)
                                    .hint_text("e.g. /path/to/recording.mp4"),
                            );
                        });
                        ui.add_space(16.0);

                        // --- Options: progressive disclosure; defaults fit most ---
                        egui::CollapsingHeader::new(step_title("Options"))
                            .id_salt("options")
                            .default_open(false)
                            .show(ui, |ui| {
                                card_frame().show(ui, |ui| {
                                    ui.allocate_space(egui::vec2(ui.available_width(), 0.0));
                                    ui.add_enabled_ui(!busy, |ui| {
                                        let mut model_changed = false;
                                        ui.horizontal(|ui| {
                                            ui.allocate_ui(egui::vec2(118.0, 24.0), |ui| {
                                                ui.label("Model");
                                            });
                                            egui::ComboBox::from_id_salt("model")
                                                .selected_text(self.model.label())
                                                .show_ui(ui, |ui| {
                                                    model_changed |= ui
                                                        .selectable_value(
                                                            &mut self.model,
                                                            ModelSize::Nano,
                                                            ModelSize::Nano.label(),
                                                        )
                                                        .changed();
                                                    model_changed |= ui
                                                        .selectable_value(
                                                            &mut self.model,
                                                            ModelSize::Full,
                                                            ModelSize::Full.label(),
                                                        )
                                                        .changed();
                                                });
                                        });
                                        if model_changed {
                                            self.refresh_ready();
                                        }

                                        ui.horizontal(|ui| {
                                            ui.allocate_ui(egui::vec2(118.0, 24.0), |ui| {
                                                ui.label("Language");
                                            });
                                            egui::ComboBox::from_id_salt("language")
                                                .selected_text(if self.lang_code == "auto" {
                                                    "Auto-detect".to_string()
                                                } else {
                                                    self.lang_code.clone()
                                                })
                                                .show_ui(ui, |ui| {
                                                    ui.selectable_value(
                                                        &mut self.lang_code,
                                                        "auto".to_string(),
                                                        "Auto-detect",
                                                    );
                                                    for code in Language::SUPPORTED {
                                                        ui.selectable_value(
                                                            &mut self.lang_code,
                                                            code.to_string(),
                                                            code,
                                                        );
                                                    }
                                                });
                                        });

                                        ui.horizontal(|ui| {
                                            ui.allocate_ui(egui::vec2(118.0, 24.0), |ui| {
                                                ui.label("Transcript style");
                                            });
                                            egui::ComboBox::from_id_salt("mode")
                                                .selected_text(match self.mode {
                                                    TranscriptMode::Verbatim => {
                                                        "Verbatim (exact words)"
                                                    }
                                                    TranscriptMode::Clean => {
                                                        "Clean (tidier sentences)"
                                                    }
                                                })
                                                .show_ui(ui, |ui| {
                                                    ui.selectable_value(
                                                        &mut self.mode,
                                                        TranscriptMode::Verbatim,
                                                        "Verbatim (exact words)",
                                                    );
                                                    ui.selectable_value(
                                                        &mut self.mode,
                                                        TranscriptMode::Clean,
                                                        "Clean (tidier sentences)",
                                                    );
                                                });
                                        });
                                    });
                                    ui.horizontal_wrapped(|ui| {
                                        ui.add_enabled_ui(!busy, |ui| {
                                            let wt_enabled = self.capabilities.word_timestamps;
                                            let wt = ui.add_enabled(
                                                wt_enabled,
                                                egui::Checkbox::new(
                                                    &mut self.word_timestamps,
                                                    "Include word timestamps (for subtitles)",
                                                ),
                                            );
                                            if !wt_enabled {
                                                wt.on_hover_text(
                                                    "This backend does not report word timestamps; \
                                                     subtitle files fall back to plain-text cues.",
                                                );
                                            }
                                        });
                                        ui.colored_label(
                                            MUTED,
                                            format!(
                                                "{} model · {}",
                                                self.model.dir_name(),
                                                model_cost_text(self.model)
                                            ),
                                        );
                                    });
                                });
                            });
                        ui.add_space(16.0);

                        // --- Step 2: transcribe ---
                        ui.label(step_title("2 · Transcribe to text"));
                        ui.add_space(6.0);
                        card_frame().show(ui, |ui| {
                            ui.allocate_space(egui::vec2(ui.available_width(), 0.0));
                            if self.ready_pending() {
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.label("Checking that everything is ready…");
                                });
                            } else if let Some((_, Err(e))) = &self.ready {
                                ui.colored_label(
                                    ERROR_TEXT,
                                    format!(
                                        "Not ready yet: {e}. Downloaded files live in {}",
                                        self.store.cache_root().display()
                                    ),
                                );
                                // Repair is also offered for a corrupt installed
                                // binary that fails its probe (Spec 2 AC4).
                                let downloadable = repairable_by_download(e);
                                if downloadable && !self.mock_mode {
                                    ui.add_space(6.0);
                                    ui.horizontal(|ui| {
                                        if ui
                                            .add_enabled(
                                                !busy,
                                                egui::Button::new(format!(
                                                    "Download the missing pieces ({} model, {})",
                                                    self.model.dir_name(),
                                                    model_cost_text(self.model)
                                                )),
                                            )
                                            .clicked()
                                        {
                                            self.start_download();
                                        }
                                        if self.is_downloading()
                                            && ui.button("Cancel download").clicked()
                                        {
                                            if let Some(c) = &self.dl_cancel {
                                                c.cancel();
                                            }
                                        }
                                    });
                                }
                            } else if self.ready_ok() {
                                ui.colored_label(MUTED, "Ready to transcribe.");
                            }
                            // Exactly one banner at a time: error wins.
                            if let Some(err) = &self.error {
                                ui.colored_label(ERROR_TEXT, err);
                            } else if let Some(note) = &self.notice {
                                ui.colored_label(OK_TEXT, note);
                            }

                            ui.add_space(8.0);
                            if self.is_downloading() {
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.label("Downloading… progress shows in Details below.");
                                    if ui.button("Cancel download").clicked() {
                                        if let Some(c) = &self.dl_cancel {
                                            c.cancel();
                                        }
                                    }
                                });
                            } else if let RunState::Running { stage, .. } = &self.state {
                                let label = stage.as_ref().map(stage_label).unwrap_or_default();
                                let elapsed = self
                                    .job_started
                                    .map(|t| t.elapsed())
                                    .unwrap_or_default();
                                // Spec 11: the same expected-total model
                                // drives both the bar and the remaining
                                // label, so they can never contradict.
                                let expected = match (self.current_duration, self.job_model) {
                                    (Some(d), Some(m)) => Some(expected_total_seconds(d, m)),
                                    _ => None,
                                };
                                // Stage-mapped progress (Spec 9): moves
                                // honestly, never fakes a precise percent.
                                ui.add(
                                    egui::ProgressBar::new(progress_fraction(
                                        stage.as_ref(),
                                        elapsed,
                                        expected,
                                    ))
                                    .animate(true)
                                    .desired_height(12.0)
                                    .desired_width(ui.available_width()),
                                );
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.label(format!("{label} ({})", format_elapsed(elapsed)));
                                    if let Some(remaining) =
                                        format_remaining(elapsed, expected)
                                    {
                                        ui.colored_label(MUTED, remaining);
                                    }
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.button("Cancel").clicked() {
                                                self.cancel_job();
                                            }
                                        },
                                    );
                                });
                            } else {
                                let can_start =
                                    !busy && self.ready_ok() && self.selected_media().is_some();
                                let button = if can_start {
                                    egui::Button::new(
                                        egui::RichText::new("Transcribe to text")
                                            .color(egui::Color32::WHITE),
                                    )
                                    .fill(AMBER)
                                    .min_size(egui::vec2(ui.available_width(), 44.0))
                                } else {
                                    egui::Button::new("Transcribe to text")
                                        .min_size(egui::vec2(ui.available_width(), 44.0))
                                };
                                let resp = ui.add_enabled(can_start, button);
                                if resp.clicked() {
                                    self.start_job();
                                }
                                if !can_start {
                                    resp.on_hover_text(self.disabled_reason());
                                }
                            }
                        });

                        // --- Live transcript (Spec 9: while running only) ---
                        if self.is_running() {
                            ui.add_space(16.0);
                            ui.label(step_title("Live transcript"));
                            ui.add_space(6.0);
                            live_card_frame().show(ui, |ui| {
                                ui.allocate_space(egui::vec2(ui.available_width(), 0.0));
                                egui::ScrollArea::vertical()
                                    .id_salt("live_transcript")
                                    .max_height(140.0)
                                    .stick_to_bottom(true)
                                    .show(ui, |ui| {
                                        if self.live_transcript.is_empty() {
                                            ui.colored_label(
                                                MUTED,
                                                "Waiting for transcript text… \
                                                 (the model may only hand over the text at the end)",
                                            );
                                        } else {
                                            // Display-only shaping (Spec 10):
                                            // Arabic joined + visual order.
                                            ui.add(
                                                egui::Label::new(shape_for_display(
                                                    &self.live_transcript,
                                                ))
                                                .selectable(true),
                                            );
                                        }
                                    });
                            });
                        }

                        // --- Result card (only once there is something to show) ---
                        if self.completed.is_some() {
                            ui.add_space(16.0);
                            ui.label(step_title("Your transcript is ready"));
                            ui.add_space(6.0);
                            let result_resp = result_card_frame().show(ui, |ui| {
                                if let Some(done) = &self.completed {
                                    ui.colored_label(
                                        MUTED,
                                        format!("Transcribed from {}", done.source.display()),
                                    );
                                }
                                egui::ScrollArea::vertical()
                                    .id_salt("transcript")
                                    .max_height(160.0)
                                    .show(ui, |ui| {
                                        if let Some(done) = &self.completed {
                                            // Honestly read-only: selectable text, no fake editor.
                                            // Shaping is display-only; the saved
                                            // transcript stays in logical order.
                                            ui.add(
                                                egui::Label::new(shape_for_display(
                                                    &done.transcript.text,
                                                ))
                                                .selectable(true),
                                            );
                                        }
                                    });
                                ui.add_space(10.0);
                                ui.horizontal_wrapped(|ui| {
                                    if ui.button("Copy text").clicked() {
                                        let text = self
                                            .completed
                                            .as_ref()
                                            .map(|c| c.transcript.text.clone())
                                            .unwrap_or_default();
                                        ui.ctx().copy_text(text);
                                        self.notice =
                                            Some("Transcript copied to clipboard.".to_string());
                                        self.error = None;
                                    }
                                    ui.label("Save as:");
                                    let can_save = !self.is_running() && self.completed.is_some();
                                    for ext in ["txt", "srt", "vtt"] {
                                        if ui
                                            .add_enabled(
                                                can_save,
                                                egui::Button::new(self.save_label(ext)),
                                            )
                                            .clicked()
                                        {
                                            self.save_completed(ext);
                                        }
                                    }
                                });
                            });
                            if self.result_just_shown {
                                result_resp.response.scroll_to_me(Some(egui::Align::Center));
                                self.result_just_shown = false;
                            }
                        }

                        // --- Details: the activity log, tucked away by default ---
                        ui.add_space(16.0);
                        egui::CollapsingHeader::new("Details and activity log")
                            .default_open(false)
                            .show(ui, |ui| {
                                ui.colored_label(
                                    MUTED,
                                    "Download progress and technical messages appear here.",
                                );
                                egui::ScrollArea::vertical()
                                    .id_salt("log")
                                    .max_height(100.0)
                                    .stick_to_bottom(true)
                                    .show(ui, |ui| {
                                        for line in &self.logs {
                                            ui.label(line);
                                        }
                                    });
                            });
                    });
            });
    }
}

/// A white card with a soft sand border — the building block for the
/// three guided steps and the result area (Spec 3/11).
fn card_frame() -> egui::Frame {
    tinted_card_frame(CARD, BORDER, 1.0)
}

/// Card with an explicit fill/stroke, so the live and result panels can
/// be told apart from the plain step cards at a glance (Spec 11):
/// live streams on a warm tint, a finished result gets an amber edge.
fn tinted_card_frame(fill: egui::Color32, stroke: egui::Color32, stroke_width: f32) -> egui::Frame {
    egui::Frame::group(&egui::Style::default())
        .fill(fill)
        .stroke(egui::Stroke::new(stroke_width, stroke))
        .rounding(egui::Rounding::same(12.0))
        .inner_margin(egui::Margin::same(14.0))
}

/// In-progress live transcript: warm hover tint + amber border.
fn live_card_frame() -> egui::Frame {
    tinted_card_frame(CARD_HOVER, AMBER, 1.0)
}

/// Finished result: white card, stronger amber border = "done".
fn result_card_frame() -> egui::Frame {
    tinted_card_frame(CARD, AMBER, 1.5)
}

/// A step heading ("Step 1 · …") in the body ink.
fn step_title(text: &str) -> egui::RichText {
    egui::RichText::new(text).size(16.0).color(INK)
}

fn stage_label(stage: &Stage) -> String {
    match stage {
        Stage::ExtractingAudio => "Extracting audio (ffmpeg)…".to_string(),
        Stage::LoadingModel(model) => format!("Loading model ({})…", model.dir_name()),
        Stage::Transcribing => "Transcribing…".to_string(),
        Stage::Done => "Done".to_string(),
    }
}

/// Parse ffmpeg's `Duration: HH:MM:SS.cc` log line into seconds
/// (Spec 11). Returns `None` for unrelated lines and `Duration: N/A`.
fn parse_ffmpeg_duration(line: &str) -> Option<f64> {
    let rest = line.split("Duration: ").nth(1)?;
    let token = rest.split(|c: char| c == ',' || c.is_whitespace()).next()?;
    let mut parts = token.splitn(3, ':');
    let hours: f64 = parts.next()?.parse().ok()?;
    let minutes: f64 = parts.next()?.parse().ok()?;
    let seconds: f64 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || !(hours >= 0.0 && minutes >= 0.0 && seconds >= 0.0) {
        return None;
    }
    Some(hours * 3600.0 + minutes * 60.0 + seconds)
}

/// Expected total wall-clock seconds for a job (Spec 11): a fixed 2s
/// overhead plus duration at a conservative throughput rate per model.
fn expected_total_seconds(duration_secs: f64, model: ModelSize) -> f64 {
    let rate = match model {
        ModelSize::Nano => 15.0,
        ModelSize::Full => 4.0,
    };
    2.0 + duration_secs / rate
}

/// Honest, coarse progress fraction (Spec 9/11): no backend here reports
/// a truthful percent, so the bar is stage-mapped and creeps inside the
/// Transcribing band — it moves, but never claims 100% before the job
/// actually completes. With a known expected total it advances linearly
/// with elapsed/expected toward (never past) 0.90; without one it keeps
/// the Spec 9 time asymptote. Monotonic within a run, always in (0, 1)
/// except Done at 1.0.
fn progress_fraction(stage: Option<&Stage>, elapsed: Duration, expected: Option<f64>) -> f32 {
    let t = elapsed.as_secs_f32();
    match stage {
        None => 0.05,
        Some(Stage::ExtractingAudio) => 0.10,
        Some(Stage::LoadingModel(_)) => 0.25,
        Some(Stage::Transcribing) => match expected {
            // Known duration: 0.45 at t=0, 0.675 at t=e/2, 0.90 at t>=e.
            Some(e) if e > 0.0 => {
                let ratio = (f64::from(t) / e).clamp(0.0, 1.0) as f32;
                0.45 + 0.45 * ratio
            }
            // Unknown duration: 0.45 at t=0, ~0.68 at 2 min, ~0.83 at
            // 10 min, never reaching 0.90.
            _ => 0.45 + 0.45 * (t / (t + 120.0)),
        },
        Some(Stage::Done) => 1.0,
    }
}

/// Estimated remaining time for the progress row (Spec 11). `None`
/// when no estimate is available; "Finishing…" once elapsed passes the
/// estimate; otherwise "~m:ss left (estimate)".
fn format_remaining(elapsed: Duration, expected: Option<f64>) -> Option<String> {
    let expected = expected?;
    let elapsed_secs = elapsed.as_secs_f64();
    if elapsed_secs >= expected {
        return Some("Finishing…".to_string());
    }
    let remaining_secs = (expected - elapsed_secs).ceil() as u64;
    Some(format!(
        "~{}:{:02} left (estimate)",
        remaining_secs / 60,
        remaining_secs % 60
    ))
}

/// `"0:12"` / `"12s"` style elapsed label for the progress row.
fn format_elapsed(elapsed: Duration) -> String {
    let secs = elapsed.as_secs();
    if secs < 60 {
        format!("{secs}s elapsed")
    } else {
        format!("{}:{:02} elapsed", secs / 60, secs % 60)
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_edit_after_browse_always_wins() {
        // Browse/drop fill the field; a later edit is the source. Regression:
        // Spec 1 kept a separate `picked` path that shadowed typed edits.
        let after_browse = "/videos/picked.mp4";
        assert_eq!(
            effective_source(after_browse),
            Some(PathBuf::from("/videos/picked.mp4"))
        );
        let after_edit = "/videos/typed.mp4";
        assert_eq!(
            effective_source(after_edit),
            Some(PathBuf::from("/videos/typed.mp4"))
        );
        assert_eq!(effective_source("   "), None);
        assert_eq!(
            effective_source("  /a/b.mkv "),
            Some(PathBuf::from("/a/b.mkv"))
        );
    }

    #[test]
    fn save_targets_completed_jobs_own_source() {
        // Even if the path field now names a different file, dest comes
        // from the completed job's source.
        let job_source = PathBuf::from("/media/lecture.mp4");
        assert_eq!(
            dest_for(&job_source, "txt"),
            PathBuf::from("/media/lecture.txt")
        );
        assert_eq!(
            dest_for(&job_source, "srt"),
            PathBuf::from("/media/lecture.srt")
        );
    }

    #[test]
    fn existing_output_requires_confirmation() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("out.txt");
        assert_eq!(save_decision(&dest, false), SaveDecision::Write);
        std::fs::write(&dest, b"x").unwrap();
        assert_eq!(save_decision(&dest, false), SaveDecision::NeedsConfirm);
        assert_eq!(save_decision(&dest, true), SaveDecision::Write);
    }

    #[test]
    fn audio_and_video_extensions_are_all_accepted() {
        // Spec 7: audio-only files are first-class inputs, so every audio
        // extension must stay inside the accepted media set.
        for ext in AUDIO_EXTENSIONS {
            assert!(
                MEDIA_EXTENSIONS.contains(&ext),
                "audio extension {ext} is missing from MEDIA_EXTENSIONS"
            );
        }
        for ext in ["mp4", "mkv"] {
            assert!(MEDIA_EXTENSIONS.contains(&ext), "video {ext} missing");
        }
        let unique: std::collections::HashSet<_> = MEDIA_EXTENSIONS.iter().collect();
        assert_eq!(unique.len(), MEDIA_EXTENSIONS.len(), "duplicate extension");
    }

    #[test]
    fn broken_ffmpeg_is_not_repairable_by_download() {
        // Bugfix regression: a broken ffmpeg used to be reported as
        // BackendFailed, so the GUI offered a download that cannot fix it.
        let broken = TranscribeError::ToolBroken {
            tool: "ffmpeg".to_string(),
            reason: "did not answer --version".to_string(),
        };
        assert!(!repairable_by_download(&broken));
        assert!(repairable_by_download(&TranscribeError::BackendNotFound {
            path: PathBuf::from("/no/such/binary"),
        }));
        assert!(repairable_by_download(&TranscribeError::ModelMissing {
            dir: PathBuf::from("/cache/models/nano"),
            missing: vec!["model.safetensors".into()],
        }));
        assert!(repairable_by_download(&TranscribeError::BackendFailed {
            exit: Some(1),
            stderr_tail: String::new(),
        }));
        // These are not fixed by re-downloading our artifacts.
        assert!(!repairable_by_download(&TranscribeError::DownloadFailed {
            url: "https://x".into(),
            message: "nope".into(),
        }));
        assert!(!repairable_by_download(&TranscribeError::InvalidOutput(
            "bad".into()
        )));
        assert!(!repairable_by_download(&TranscribeError::Io("io".into())));
        assert!(!repairable_by_download(&TranscribeError::Cancelled));
    }

    #[test]
    fn disabled_reason_is_specific() {
        // Reason strings are user-facing; pin them so they don't regress to
        // a misleading "download" hint for non-download problems.
        let mut app = App::new();
        // Ready + no file selected -> ask to choose a file.
        app.ready = Some((ModelSize::Nano, Ok(())));
        app.path_text.clear();
        assert_eq!(app.disabled_reason(), "Choose a file in Step 1 first.");

        // Not ready -> point at the problem above (not "download").
        app.ready = Some((
            ModelSize::Nano,
            Err(TranscribeError::ToolBroken {
                tool: "ffmpeg".into(),
                reason: "x".into(),
            }),
        ));
        assert!(app
            .disabled_reason()
            .contains("Fix the problem shown above"));
        assert!(!app.disabled_reason().to_lowercase().contains("download"));

        // Busy.
        app.ready = Some((ModelSize::Nano, Ok(())));
        app.path_text = "/tmp/a.mp3".into();
        app.state = RunState::Running {
            cancel: CancelToken::new(),
            stage: None,
        };
        assert!(app.disabled_reason().contains("wait"));
    }

    #[test]
    fn model_cost_text_shows_download_size() {
        let nano = model_cost_text(ModelSize::Nano);
        let full = model_cost_text(ModelSize::Full);
        assert!(nano.starts_with("0.9 GB"), "{nano}");
        assert!(full.starts_with("4.3 GB"), "{full}");
        assert!(full.contains("13 GB RAM"), "{full}");
    }

    // --- Spec 3 design-system contrast gate (AC1): every text pairing ---
    // --- used by the theme must clear WCAG AA for normal text (4.5:1). ---

    #[test]
    fn body_and_muted_text_pass_aa_on_grounds() {
        for (fg, bg, what) in [
            (INK, CREAM, "body ink on cream"),
            (INK, CARD, "body ink on card"),
            (MUTED, CREAM, "muted on cream"),
            (MUTED, CARD, "muted on card"),
        ] {
            let ratio = contrast_ratio(fg, bg);
            assert!(ratio >= 4.5, "{what}: contrast {ratio:.2} < 4.5");
        }
    }

    #[test]
    fn primary_button_text_passes_aa() {
        for bg in [AMBER, AMBER_DARK] {
            let ratio = contrast_ratio(egui::Color32::WHITE, bg);
            assert!(ratio >= 4.5, "white on {bg:?}: contrast {ratio:.2} < 4.5");
        }
    }

    #[test]
    fn status_text_passes_aa_on_cream() {
        assert!(contrast_ratio(ERROR_TEXT, CREAM) >= 4.5);
        assert!(contrast_ratio(OK_TEXT, CREAM) >= 4.5);
    }

    #[test]
    fn amber_accent_is_visible_against_cream() {
        // Accent used for large/important elements: WCAG non-text 3:1 floor.
        assert!(contrast_ratio(AMBER, CREAM) >= 3.0);
        assert!(contrast_ratio(AMBER, CARD) >= 3.0);
    }

    #[test]
    fn progress_fraction_is_monotonic_and_honest() {
        // Spec 9: no fake 100% before completion; stages advance in order;
        // the Transcribing band creeps but stays below 0.90.
        let extract = progress_fraction(Some(&Stage::ExtractingAudio), Duration::ZERO, None);
        let load = progress_fraction(
            Some(&Stage::LoadingModel(ModelSize::Nano)),
            Duration::ZERO,
            None,
        );
        let transcribe_early = progress_fraction(Some(&Stage::Transcribing), Duration::ZERO, None);
        let transcribe_late =
            progress_fraction(Some(&Stage::Transcribing), Duration::from_secs(600), None);
        let done = progress_fraction(Some(&Stage::Done), Duration::ZERO, None);
        assert!(extract < load && load < transcribe_early, "stage order");
        assert!(transcribe_early < transcribe_late, "creeps over time");
        assert!(
            transcribe_late < 0.90,
            "never claims near-done: {transcribe_late}"
        );
        assert_eq!(done, 1.0);
        for f in [extract, load, transcribe_early, transcribe_late] {
            assert!(f > 0.0 && f < 1.0, "in (0,1): {f}");
        }
    }

    #[test]
    fn parse_ffmpeg_duration_handles_real_and_unrelated_lines() {
        // Spec 11 AC2: real ffmpeg header line, bare line, non-duration
        // lines, and the N/A placeholder.
        let with_prefix =
            parse_ffmpeg_duration("  Duration: 01:23:45.67, start: 0.000000").unwrap();
        assert!((with_prefix - 5025.67).abs() < 0.001, "{with_prefix}");
        assert_eq!(parse_ffmpeg_duration("Duration: 00:00:07.50"), Some(7.5));
        assert_eq!(parse_ffmpeg_duration("Stream #0:0: Audio: aac"), None);
        assert_eq!(parse_ffmpeg_duration("Duration: N/A"), None);
        assert_eq!(parse_ffmpeg_duration(""), None);
        assert_eq!(parse_ffmpeg_duration("Duration: abc"), None);
    }

    #[test]
    fn expected_total_seconds_uses_model_rates() {
        // 2s overhead + duration/rate (Nano 15x, Full 4x, Spec 11).
        assert!((expected_total_seconds(150.0, ModelSize::Nano) - 12.0).abs() < 0.001);
        assert!((expected_total_seconds(8.0, ModelSize::Full) - 4.0).abs() < 0.001);
        assert!((expected_total_seconds(0.0, ModelSize::Nano) - 2.0).abs() < 0.001);
    }

    #[test]
    fn known_duration_progress_beats_unknown_and_caps_at_ninety() {
        // Spec 11 AC2: with a known expected total the bar tracks
        // elapsed/expected; it is ahead of the unknown-duration creep
        // at the same elapsed time and never exceeds the 0.90 cap
        // before Done (1.0 is reserved for completion).
        let expected = 100.0;
        let half = Duration::from_secs_f64(expected / 2.0);
        let known = progress_fraction(Some(&Stage::Transcribing), half, Some(expected));
        assert!((f64::from(known) - 0.675).abs() < 0.001, "{known}");
        let unknown = progress_fraction(Some(&Stage::Transcribing), half, None);
        assert!(
            known > unknown,
            "known {known} should be ahead of unknown {unknown}"
        );
        for elapsed in [
            Duration::ZERO,
            half,
            Duration::from_secs_f64(expected - 1.0),
            Duration::from_secs_f64(expected),
            Duration::from_secs_f64(expected * 10.0),
        ] {
            let f = progress_fraction(Some(&Stage::Transcribing), elapsed, Some(expected));
            assert!(f <= 0.90, "capped at 0.90 before Done: {f} at {elapsed:?}");
            assert!(f > 0.0 && f < 1.0, "in (0,1): {f}");
        }
        // Before the estimate runs out it is strictly below the cap…
        let just_before = progress_fraction(
            Some(&Stage::Transcribing),
            Duration::from_secs_f64(expected - 1.0),
            Some(expected),
        );
        assert!(just_before < 0.90, "{just_before}");
        // …and other stages ignore `expected` entirely.
        assert_eq!(
            progress_fraction(Some(&Stage::Done), half, Some(expected)),
            1.0
        );
        assert_eq!(
            progress_fraction(Some(&Stage::ExtractingAudio), half, Some(expected)),
            progress_fraction(Some(&Stage::ExtractingAudio), half, None)
        );
    }

    #[test]
    fn format_remaining_covers_unknown_running_and_finishing() {
        // Spec 11 AC1: no estimate → no label; running → "~m:ss left
        // (estimate)"; past the estimate → "Finishing…", never a fake 0.
        assert_eq!(format_remaining(Duration::from_secs(10), None), None);
        assert_eq!(
            format_remaining(Duration::ZERO, Some(80.0)).as_deref(),
            Some("~1:20 left (estimate)")
        );
        assert_eq!(
            format_remaining(Duration::from_secs(20), Some(80.0)).as_deref(),
            Some("~1:00 left (estimate)")
        );
        assert_eq!(
            format_remaining(Duration::from_secs(80), Some(80.0)).as_deref(),
            Some("Finishing…")
        );
        assert_eq!(
            format_remaining(Duration::from_secs(600), Some(80.0)).as_deref(),
            Some("Finishing…")
        );
    }

    #[test]
    fn font_definitions_include_readex_and_plex_arabic() {
        // Spec 10 AC1: embedded faces registered, Proportional leads with
        // Readex, named heading/button families carry Plex Arabic fallback.
        let fonts = build_font_definitions();
        for name in ["readex", "readex-medium", "readex-bold", "plex-arabic"] {
            assert!(fonts.font_data.contains_key(name), "missing font {name}");
        }
        let proportional = fonts
            .families
            .get(&egui::FontFamily::Proportional)
            .expect("proportional family");
        assert_eq!(proportional.first().map(String::as_str), Some("readex"));
        assert!(proportional.contains(&"plex-arabic".to_owned()));
        // Bundled egui defaults remain as last-resort fallback.
        assert!(proportional.contains(&"Ubuntu-Light".to_owned()));

        let monospace = fonts
            .families
            .get(&egui::FontFamily::Monospace)
            .expect("monospace family");
        assert_eq!(monospace.first().map(String::as_str), Some("plex-arabic"));

        for family in ["readex-bold", "readex-medium"] {
            let faces = fonts
                .families
                .get(&egui::FontFamily::Name(family.into()))
                .unwrap_or_else(|| panic!("missing family {family}"));
            assert_eq!(faces.first().map(String::as_str), Some(family));
            assert!(faces.contains(&"plex-arabic".to_owned()), "{family}");
        }
    }

    #[test]
    fn elapsed_label_formats_seconds_and_minutes() {
        assert_eq!(format_elapsed(Duration::from_secs(0)), "0s elapsed");
        assert_eq!(format_elapsed(Duration::from_secs(45)), "45s elapsed");
        assert_eq!(format_elapsed(Duration::from_secs(65)), "1:05 elapsed");
        assert_eq!(format_elapsed(Duration::from_secs(600)), "10:00 elapsed");
    }
}
