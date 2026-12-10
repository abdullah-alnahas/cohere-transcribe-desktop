//! gpui application view (Spec 12): a thin view over the persistent
//! job worker, ported from the egui app (backup at
//! `/tmp/opencode/app-egui-orig.rs`). All behaviour lives in
//! `store`/`runner`/`render`/`download`; this module only collects
//! inputs, issues worker commands, and renders the worker's event
//! stream. No readiness probe or transcription ever runs on the GUI
//! thread (Spec 2 AC3/AC7). A 50ms poll loop spawned in the
//! constructor drains the worker/download/browse channels and syncs
//! the path text input, exactly as egui's per-frame `update` did.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    anchored, deferred, div, point, prelude::*, px, relative, rgb, size, svg, Anchor, Bounds,
    ClipboardItem, Context, Div, Entity, ExternalPaths, Font, FontFallbacks, FontWeight,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Render, Rgba, ScrollHandle,
    SharedString, Stateful, Subscription, Window,
};

use crate::settings::{settings_path, Backend, Settings, Theme};
use cohere_transcribe_desktop::cli::CliTranscriber;
use cohere_transcribe_desktop::domain::{
    CancelToken, Capabilities, JobId, Language, MediaPreparer, ModelSize, Stage, TranscribeError,
    Transcriber, Transcript, TranscriptMode,
};
use cohere_transcribe_desktop::download::{run_download, DownloadEvent};
use cohere_transcribe_desktop::ffmpeg::FfmpegMediaPreparer;
use cohere_transcribe_desktop::mock::{FakeMediaPreparer, MockTranscriber};
use cohere_transcribe_desktop::progress::{
    expected_total_seconds, parse_ffmpeg_duration, progress_fraction,
};
use cohere_transcribe_desktop::render::{render_srt, render_txt, render_vtt};
use cohere_transcribe_desktop::runner::{JobSpec, WorkerDrain, WorkerEvent, WorkerHandle};
use cohere_transcribe_desktop::server::{ServerTranscriber, SwitchingTranscriber};
use cohere_transcribe_desktop::store::{model_spec, ModelStore};

use crate::i18n::{fill, Strings, UiLang};
use crate::text_input::PathTextInput;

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
// Colours are `[u8; 3]` RGB triplets so the contrast gate stays a pure,
// font/toolkit-free function (Spec 12).
// ---------------------------------------------------------------------------

pub const CREAM: [u8; 3] = [0xFA, 0xF4, 0xEA];
pub const CARD: [u8; 3] = [0xFF, 0xFF, 0xFF];
pub const CARD_HOVER: [u8; 3] = [0xFB, 0xF3, 0xE4];
pub const AMBER: [u8; 3] = [0xB4, 0x53, 0x09];
pub const AMBER_DARK: [u8; 3] = [0x92, 0x40, 0x0E];
pub const AMBER_TINT: [u8; 3] = [0xF3, 0xD9, 0xB8];
/// Titlebar ground (gpui client decorations, Linux): a shade
/// deeper than the cream page so the drag bar reads as chrome.
pub const TITLEBAR: [u8; 3] = [0xF1, 0xE6, 0xD2];
pub const INK: [u8; 3] = [0x29, 0x20, 0x18];
pub const MUTED: [u8; 3] = [0x6F, 0x5F, 0x4C];
pub const BORDER: [u8; 3] = [0xE3, 0xD5, 0xBE];
pub const ERROR_TEXT: [u8; 3] = [0xB3, 0x26, 0x1E];
pub const OK_TEXT: [u8; 3] = [0x27, 0x63, 0x2A];
pub const WHITE: [u8; 3] = [0xFF, 0xFF, 0xFF];

// Dark palette (Spec 20): warm dark brown, brand-consistent. Brand
// amber + white are theme-invariant (their AA pairing is unchanged).
pub const DARK_CREAM: [u8; 3] = [0x17, 0x14, 0x10];
pub const DARK_CARD: [u8; 3] = [0x26, 0x21, 0x1A];
pub const DARK_CARD_HOVER: [u8; 3] = [0x2F, 0x2A, 0x21];
pub const DARK_AMBER_TINT: [u8; 3] = [0x4A, 0x35, 0x20];
pub const DARK_AMBER_DARK: [u8; 3] = [0xE8, 0xA3, 0x4C];
pub const DARK_TITLEBAR: [u8; 3] = [0x10, 0x0D, 0x0A];
pub const DARK_INK: [u8; 3] = [0xF2, 0xE8, 0xD5];
pub const DARK_MUTED: [u8; 3] = [0xC9, 0xB9, 0x9B];
pub const DARK_BORDER: [u8; 3] = [0x4A, 0x40, 0x33];
pub const DARK_ERROR_TEXT: [u8; 3] = [0xFF, 0x9D, 0x8A];
pub const DARK_OK_TEXT: [u8; 3] = [0x8F, 0xD6, 0x94];

/// Active theme (Spec 20 seam): set only by the view (construction +
/// Appearance toggle); read by the `tone_*` accessors. Unit tests
/// assert dark contrast from the `DARK_*` consts directly and never
/// mutate this.
static DARK_MODE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn dark_mode() -> bool {
    DARK_MODE.load(std::sync::atomic::Ordering::Relaxed)
}

fn set_dark_mode(dark: bool) {
    DARK_MODE.store(dark, std::sync::atomic::Ordering::Relaxed);
}

fn tone_cream() -> [u8; 3] {
    if DARK_MODE.load(std::sync::atomic::Ordering::Relaxed) {
        DARK_CREAM
    } else {
        CREAM
    }
}
pub(crate) fn tone_card() -> [u8; 3] {
    if DARK_MODE.load(std::sync::atomic::Ordering::Relaxed) {
        DARK_CARD
    } else {
        CARD
    }
}
fn tone_card_hover() -> [u8; 3] {
    if DARK_MODE.load(std::sync::atomic::Ordering::Relaxed) {
        DARK_CARD_HOVER
    } else {
        CARD_HOVER
    }
}
pub(crate) fn tone_amber_tint() -> [u8; 3] {
    if DARK_MODE.load(std::sync::atomic::Ordering::Relaxed) {
        DARK_AMBER_TINT
    } else {
        AMBER_TINT
    }
}
fn tone_amber_dark() -> [u8; 3] {
    if DARK_MODE.load(std::sync::atomic::Ordering::Relaxed) {
        DARK_AMBER_DARK
    } else {
        AMBER_DARK
    }
}
fn tone_titlebar() -> [u8; 3] {
    if DARK_MODE.load(std::sync::atomic::Ordering::Relaxed) {
        DARK_TITLEBAR
    } else {
        TITLEBAR
    }
}
pub(crate) fn tone_ink() -> [u8; 3] {
    if DARK_MODE.load(std::sync::atomic::Ordering::Relaxed) {
        DARK_INK
    } else {
        INK
    }
}
fn tone_muted() -> [u8; 3] {
    if DARK_MODE.load(std::sync::atomic::Ordering::Relaxed) {
        DARK_MUTED
    } else {
        MUTED
    }
}
pub(crate) fn tone_border() -> [u8; 3] {
    if DARK_MODE.load(std::sync::atomic::Ordering::Relaxed) {
        DARK_BORDER
    } else {
        BORDER
    }
}
fn tone_error_text() -> [u8; 3] {
    if DARK_MODE.load(std::sync::atomic::Ordering::Relaxed) {
        DARK_ERROR_TEXT
    } else {
        ERROR_TEXT
    }
}
fn tone_ok_text() -> [u8; 3] {
    if DARK_MODE.load(std::sync::atomic::Ordering::Relaxed) {
        DARK_OK_TEXT
    } else {
        OK_TEXT
    }
}

/// gpui colour for an `[u8; 3]` RGB triplet.
fn col(c: [u8; 3]) -> Rgba {
    rgb((u32::from(c[0]) << 16) | (u32::from(c[1]) << 8) | u32::from(c[2]))
}

/// Empty window-space bounds, the initial value of the overlay
/// anchor cells (gear / dropdown toggles / open popups, Spec 16).
/// A zero-size bounds contains no point, so outside-click checks
/// against a never-painted cell safely miss.
fn zero_bounds() -> Bounds<Pixels> {
    Bounds::new(point(px(0.), px(0.)), size(px(0.), px(0.)))
}

/// Embedded font faces (Spec 16): Inter for Latin, Noto Sans Arabic as
/// fallback for Arabic glyphs. Registered once in `main` via
/// `add_fonts`; the family names are the contract `base_font` builds
/// on. (IBM Plex Sans Arabic stays in `assets/fonts/` for the lib
/// `textshape` module that embeds it, but is no longer part of the
/// UI font set.)
pub const FONT_FAMILY: &str = "Inter";
pub const FONT_FALLBACK_FAMILY: &str = "Noto Sans Arabic";
pub const FONT_FILES: [&[u8]; 7] = [
    include_bytes!("../assets/fonts/Inter-Regular.ttf"),
    include_bytes!("../assets/fonts/Inter-Medium.ttf"),
    include_bytes!("../assets/fonts/Inter-SemiBold.ttf"),
    include_bytes!("../assets/fonts/Inter-Bold.ttf"),
    include_bytes!("../assets/fonts/NotoSansArabic-Regular.ttf"),
    include_bytes!("../assets/fonts/NotoSansArabic-Medium.ttf"),
    include_bytes!("../assets/fonts/NotoSansArabic-Bold.ttf"),
];

/// Titlebar gear icon (Spec 16): an embedded SVG, not a text glyph —
/// the gear codepoint is absent from Inter and Noto Sans Arabic.
static GEAR_SVG: &[u8] = include_bytes!("../assets/icon/gear.svg");

/// Base UI font (Spec 12 replaces egui's `build_font_definitions`):
/// Inter with Noto Sans Arabic fallback. Weights are selected per
/// element via `FontWeight` (font-kit matches the embedded weights
/// by family name): body text regular, buttons/labels medium,
/// headings bold, small text regular.
pub fn base_font() -> Font {
    Font {
        family: FONT_FAMILY.into(),
        fallbacks: Some(FontFallbacks::from_fonts(vec![
            FONT_FALLBACK_FAMILY.to_string()
        ])),
        ..Default::default()
    }
}

/// WCAG 2.x relative luminance of an sRGB colour.
fn relative_luminance(c: [u8; 3]) -> f64 {
    fn lin(v: u8) -> f64 {
        let s = f64::from(v) / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
}

/// WCAG contrast ratio between two colours (1.0 = identical, 21.0 = black/white).
pub fn contrast_ratio(a: [u8; 3], b: [u8; 3]) -> f64 {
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
/// Sendable snapshot of the gpui window/display raw handles, used as
/// the rfd file-dialog parent on the dialog thread.
struct ParentHandle {
    window: raw_window_handle::RawWindowHandle,
    display: raw_window_handle::RawDisplayHandle,
}

// SAFETY: the raw handles bottom out in plain ids (XID / display
// pointer) that are only read on the dialog thread; this mirrors
// rfd's own cross-thread parent handling.
unsafe impl Send for ParentHandle {}

impl raw_window_handle::HasWindowHandle for ParentHandle {
    fn window_handle(
        &self,
    ) -> Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError> {
        // SAFETY: handles were borrowed from the live gpui window at
        // click time; rfd only reads them to build the portal parent
        // identifier ("x11:<xid>") on the dialog thread.
        Ok(unsafe { raw_window_handle::WindowHandle::borrow_raw(self.window) })
    }
}

impl raw_window_handle::HasDisplayHandle for ParentHandle {
    fn display_handle(
        &self,
    ) -> Result<raw_window_handle::DisplayHandle<'_>, raw_window_handle::HandleError> {
        // SAFETY: see window_handle above.
        Ok(unsafe { raw_window_handle::DisplayHandle::borrow_raw(self.display) })
    }
}

struct CompletedJob {
    source: PathBuf,
    transcript: Transcript,
}

/// Which overlay dropdown (Spec 16 replaces egui's ComboBox popups
/// and Spec 12's in-flow accordion lists) is currently open under
/// Options. The UI-language and Model pickers moved to the titlebar
/// settings popover, so only these two remain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DropdownKind {
    Language,
    Mode,
}

/// Change fingerprint compared across poll ticks (see `poll_snapshot`).
#[derive(PartialEq)]
struct PollSnapshot {
    path_text: String,
    logs_len: usize,
    last_log: Option<String>,
    error: Option<String>,
    notice: Option<String>,
    ready_pending: bool,
    ready_ok: bool,
    running: bool,
    downloading: bool,
    has_completed: bool,
    word_timestamps: bool,
    model: ModelSize,
    queue_len: usize,
    batch_current: usize,
    batch_total: usize,
}

/// Which scrollable region a custom scrollbar thumb belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ScrollKind {
    Main,
    Result,
    Log,
}

pub struct TranscribeView {
    store: ModelStore,
    /// Persisted-settings file (Spec 18), resolved once at startup.
    settings_file: std::path::PathBuf,
    worker: WorkerHandle,
    worker_dead: bool,
    mock_mode: bool,

    /// Single source of truth for the media to transcribe. Browse and
    /// drag-and-drop write into it; user edits always win (Spec 2 AC1).
    /// Mirrored into the text input entity by the poll loop.
    path_text: String,
    model: ModelSize,
    /// `"auto"` or a language code.
    lang_code: String,
    ui_lang: UiLang,
    mode: TranscriptMode,
    word_timestamps: bool,
    /// Active appearance (Spec 20); mirrored into `DARK_MODE`.
    theme: Theme,
    /// Backend selector shared with the worker's
    /// `SwitchingTranscriber` (Spec 21): false = CLI, true = server.
    use_server: std::sync::Arc<std::sync::atomic::AtomicBool>,
    capabilities: Capabilities,

    state: RunState,
    /// Monotonic job ids; `current_job` filters out stale events.
    next_job_id: u64,
    current_job: Option<JobId>,
    /// Readiness for `ready.0`; `None` (or a different model) = checking.
    ready: Option<(ModelSize, Result<(), TranscribeError>)>,
    dl_rx: Option<Receiver<DownloadEvent>>,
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
    /// Pending batch files (Spec 19), front first; the running file
    /// is not in here. Empty = single-job flow.
    queue: Vec<std::path::PathBuf>,
    /// 1-based position/total while a batch runs; 0/0 = inactive.
    batch_current: usize,
    batch_total: usize,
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

    // --- gpui-only view state (no egui equivalent) ---
    path_input: Entity<PathTextInput>,
    options_open: bool,
    details_open: bool,
    open_dropdown: Option<DropdownKind>,
    /// Titlebar settings popover (Spec 16) is showing.
    settings_open: bool,
    /// Last window title pushed (runtime locale sync, Bugfix).
    last_window_title: &'static str,
    /// Window-space bounds of the gear button, each dropdown toggle,
    /// and each open popup card, refreshed every frame by
    /// `on_children_prepainted` listeners on their wrappers. The
    /// overlay popups anchor to the toggle/gear bounds, and the
    /// root outside-click handler tests presses against all of them.
    gear_bounds: Rc<Cell<Bounds<Pixels>>>,
    lang_bounds: Rc<Cell<Bounds<Pixels>>>,
    style_bounds: Rc<Cell<Bounds<Pixels>>>,
    settings_popup_bounds: Rc<Cell<Bounds<Pixels>>>,
    dropdown_popup_bounds: Rc<Cell<Bounds<Pixels>>>,
    /// In-flight browse dialog (background thread → mpsc result).
    browse_rx: Option<Receiver<Option<PathBuf>>>,
    /// Active scrollbar-thumb drag: (kind, start mouse y, start
    /// scroll magnitude, track height, max scroll magnitude).
    scroll_drag: Option<(ScrollKind, Pixels, Pixels, f32, f32)>,
    main_scroll: ScrollHandle,
    /// Scroll ranges as last seen by `render`. ScrollHandle values
    /// update during layout, one frame after the content that caused
    /// them: poll compares against these so a scrollbar that becomes
    /// necessary (e.g. the result card appearing) is repainted once
    /// the range is known, instead of staying stale on an idle poll.
    main_max_seen: f32,
    result_max_seen: f32,
    log_max_seen: f32,
    result_scroll: ScrollHandle,
    log_scroll: ScrollHandle,
    options_scroll: ScrollHandle,
    /// Poll iterations so far; drives the spinner glyph frames.
    tick: u64,
    /// Kept alive so the quit hook stays registered. See `Drop` too:
    /// window-close without app-quit (e.g. view released first) still
    /// cancels via `Drop`.
    _quit_subscription: Subscription,
}

impl TranscribeView {
    pub fn new(path_input: Entity<PathTextInput>, cx: &mut Context<Self>) -> Self {
        // The AC1 contrast gate also guards at runtime (debug builds):
        // if a future palette tweak breaks AA, it fails loudly here,
        // not silently (as in egui's `apply_theme`).
        debug_assert!(contrast_ratio(INK, CREAM) >= 4.5);
        debug_assert!(contrast_ratio(MUTED, CREAM) >= 4.5);
        debug_assert!(contrast_ratio(WHITE, AMBER) >= 4.5);
        debug_assert!(contrast_ratio(DARK_INK, DARK_CREAM) >= 4.5);
        debug_assert!(contrast_ratio(DARK_MUTED, DARK_CREAM) >= 4.5);
        let store = ModelStore::new();
        let mock_mode = std::env::var("COHERE_TRANSCRIBE_MOCK").is_ok_and(|v| v == "1");
        // Screenshot/demo aid (Spec 10 AC3): override the mock transcript
        // and its pacing via env, so Arabic can be eyeballed in the GUI
        // without a model. Unset = canned text, 30ms.
        let mock_text = std::env::var("COHERE_TRANSCRIBE_MOCK_TEXT").ok();
        let mock_delay_ms: Option<u64> = std::env::var("COHERE_TRANSCRIBE_MOCK_DELAY_MS")
            .ok()
            .and_then(|v| v.parse().ok());
        // Persisted settings load before the worker spawns so the
        // backend selector (Spec 21) can be seeded into the factory.
        let settings_file = settings_path();
        let persisted = Settings::load(&settings_file);
        let use_server = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(
            persisted.backend == Some(Backend::Server),
        ));
        let factory_use_server = use_server.clone();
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
                let cli = CliTranscriber::new(factory_store.clone());
                let server = ServerTranscriber::new(factory_store.clone());
                let transcriber: Arc<dyn Transcriber> =
                    Arc::new(SwitchingTranscriber::new(cli, server, factory_use_server));
                (preparer, transcriber)
            }
        });

        // Window closing / app quit (Spec 2 AC3, egui's `on_exit`):
        // gpui 0.3 has `Context::on_app_quit`, fired when the app quits
        // (last window closed → `cx.quit()` in `main`). Cancel in-flight
        // work instead of orphaning child processes, then ask the
        // worker to stop. `Drop` below covers view-release paths where
        // the app itself keeps running.
        let quit_subscription = cx.on_app_quit(|this, _cx| {
            this.cancel_job();
            if let Some(c) = &this.dl_cancel {
                c.cancel();
            }
            this.worker.shutdown();
            async move {}
        });

        // Persisted settings (Spec 18, loaded above): env UI language
        // (when set) wins over the file; everything else loads/defaults.
        let lang_code = match &persisted.lang_code {
            Some(code) if code == "auto" || Language::SUPPORTED.contains(&code.as_str()) => {
                code.clone()
            }
            _ => "auto".to_string(),
        };
        let mut view = Self {
            store,
            settings_file,
            worker,
            worker_dead: false,
            mock_mode,
            path_text: String::new(),
            queue: Vec::new(),
            batch_current: 0,
            batch_total: 0,
            model: persisted.model.unwrap_or_default(),
            lang_code,
            ui_lang: UiLang::from_env_opt()
                .or(persisted.ui_lang)
                .unwrap_or(UiLang::En),
            mode: persisted.mode.unwrap_or_default(),
            word_timestamps: persisted.word_timestamps.unwrap_or(false),
            theme: persisted.theme.unwrap_or_default(),
            use_server,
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
            path_input,
            options_open: false,
            details_open: false,
            open_dropdown: None,
            settings_open: false,
            last_window_title: "",
            gear_bounds: Rc::new(Cell::new(zero_bounds())),
            lang_bounds: Rc::new(Cell::new(zero_bounds())),
            style_bounds: Rc::new(Cell::new(zero_bounds())),
            settings_popup_bounds: Rc::new(Cell::new(zero_bounds())),
            dropdown_popup_bounds: Rc::new(Cell::new(zero_bounds())),
            browse_rx: None,
            main_scroll: ScrollHandle::new(),
            main_max_seen: 0.0,
            result_max_seen: 0.0,
            log_max_seen: 0.0,
            scroll_drag: None,
            result_scroll: ScrollHandle::new(),
            log_scroll: ScrollHandle::new(),
            options_scroll: ScrollHandle::new(),
            tick: 0,
            _quit_subscription: quit_subscription,
        };
        set_dark_mode(view.theme == Theme::Dark);
        let placeholder = crate::i18n::path_placeholder(view.ui_lang);
        view.path_input
            .update(cx, |input, cx| input.set_placeholder(placeholder, cx));
        view.refresh_ready();
        view.worker.capabilities();

        // Poll loop (egui's per-frame drains): every 50ms drain the
        // worker/download/browse channels, sync the text input both
        // ways, and repaint only when something changed (or while busy
        // / a readiness check is pending, so spinners and the elapsed
        // clock stay alive). Ends when the view is dropped.
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(50))
                .await;
            if this.update(cx, |view, cx| view.poll(cx)).is_err() {
                break;
            }
        })
        .detach();

        view
    }

    /// Selected UI-language copy (Spec 13).
    fn s(&self) -> &'static Strings {
        self.ui_lang.strings()
    }

    fn is_rtl(&self) -> bool {
        self.ui_lang.is_rtl()
    }

    /// Write the current choices to the settings file (Spec 18).
    /// Failures are silent by design (see `Settings::save`).
    fn persist_settings(&self) {
        let settings = Settings {
            ui_lang: Some(self.ui_lang),
            model: Some(self.model),
            lang_code: Some(self.lang_code.clone()),
            mode: Some(self.mode),
            word_timestamps: Some(self.word_timestamps),
            theme: Some(self.theme),
            backend: Some(
                if self.use_server.load(std::sync::atomic::Ordering::Relaxed) {
                    Backend::Server
                } else {
                    Backend::Cli
                },
            ),
        };
        settings.save(&self.settings_file);
    }

    /// Collapsed-accordion chevron, mirrored in RTL (▸ points the
    /// "opening" way in each direction; ▾ is direction-neutral).
    fn collapsed_chevron(&self) -> &'static str {
        if self.is_rtl() {
            "\u{25C2}"
        } else {
            "\u{25B8}"
        }
    }

    /// One poll iteration: drains + input sync + conditional repaint.
    fn poll(&mut self, cx: &mut Context<Self>) {
        self.tick = self.tick.wrapping_add(1);
        let before = self.poll_snapshot();
        self.drain_worker();
        self.drain_downloads();
        self.drain_browse(cx);
        // Pull typed edits into the source of truth. Programmatic sets
        // (browse/drop) already pushed into the input via
        // `apply_path_text`, so they read back as equal here.
        let input_text = self.path_input.read(cx).text().to_owned();
        if input_text != self.path_text {
            self.path_text = input_text;
        }
        let busy = self.is_busy();
        self.path_input.update(cx, |input, _cx| {
            input.disabled = busy;
        });
        let scroll_range_changed = f32::from(self.main_scroll.max_offset().y) != self.main_max_seen
            || f32::from(self.result_scroll.max_offset().y) != self.result_max_seen
            || f32::from(self.log_scroll.max_offset().y) != self.log_max_seen;
        if before != self.poll_snapshot() || busy || self.ready_pending() || scroll_range_changed {
            cx.notify();
        }
    }

    /// Cheap change fingerprint for `poll`: everything the render
    /// reads that can change without a click.
    fn poll_snapshot(&self) -> PollSnapshot {
        PollSnapshot {
            path_text: self.path_text.clone(),
            logs_len: self.logs.len(),
            last_log: self.logs.last().cloned(),
            error: self.error.clone(),
            notice: self.notice.clone(),
            ready_pending: self.ready_pending(),
            ready_ok: self.ready_ok(),
            running: self.is_running(),
            downloading: self.is_downloading(),
            has_completed: self.completed.is_some(),
            word_timestamps: self.capabilities.word_timestamps,
            model: self.model,
            queue_len: self.queue.len(),
            batch_current: self.batch_current,
            batch_total: self.batch_total,
        }
    }

    /// Set the path everywhere at once: the field and the text input
    /// entity the user sees/edit. Used by browse results and drops.
    fn apply_path_text(&mut self, text: String, cx: &mut Context<Self>) {
        self.path_text = text.clone();
        let input = self.path_input.clone();
        input.update(cx, |input, cx| {
            input.set_text(text, cx);
        });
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

    /// Start the queued batch (Spec 19) or, with an empty queue, the
    /// single Step-1 file exactly as before.
    fn start_job(&mut self) {
        if !self.queue.is_empty() {
            if !self.ready_ok() {
                self.refresh_ready();
                self.notice = Some(self.s().checking_readiness_first.to_string());
                self.error = None;
                return;
            }
            let media = self.queue.remove(0);
            self.batch_total = self.queue.len() + 1;
            self.batch_current = 1;
            self.start_job_for(media);
        } else if let Some(media) = self.selected_media() {
            self.batch_current = 0;
            self.batch_total = 0;
            self.start_job_for(media);
        } else {
            self.error = Some(self.s().choose_file_first.to_string());
            self.notice = None;
        }
    }

    /// Enqueue the Step-1 file (Spec 19) and clear the field for the
    /// next pick. Duplicates are ignored by `queue_add`.
    fn enqueue_current(&mut self, cx: &mut Context<Self>) {
        let Some(media) = self.selected_media() else {
            return;
        };
        if queue_add(&mut self.queue, media.clone()) {
            let name = media
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| media.display().to_string());
            self.notice = Some(self.s().render(
                self.s().queue_added,
                &[("{name}", name)],
                self.is_rtl(),
            ));
            self.error = None;
            self.apply_path_text(String::new(), cx);
        }
    }

    /// After a batch job finishes (Spec 19): start the next queued
    /// file, or end the batch. Cancel clears the whole queue; a
    /// readiness loss stops the batch with items still queued.
    fn advance_queue(&mut self, cancelled: bool) {
        if cancelled {
            self.queue.clear();
            self.batch_current = 0;
            self.batch_total = 0;
            return;
        }
        if self.batch_total == 0 {
            return;
        }
        if self.queue.is_empty() || !self.ready_ok() {
            self.batch_current = 0;
            self.batch_total = 0;
            return;
        }
        let next = self.queue.remove(0);
        self.batch_current += 1;
        self.start_job_for(next);
    }

    fn start_job_for(&mut self, media: std::path::PathBuf) {
        if !self.ready_ok() {
            self.refresh_ready();
            self.notice = Some(self.s().checking_readiness_first.to_string());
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
        // Spec 19: cancelling aborts the whole batch (the pending
        // queue is cleared when the Cancelled completion lands, and
        // also here so the list empties immediately).
        self.queue.clear();
        self.batch_current = 0;
        self.batch_total = 0;
    }

    fn cancel_download(&self) {
        if let Some(c) = &self.dl_cancel {
            c.cancel();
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
        self.notice = Some(self.s().render(
            self.s().downloading_missing_pieces,
            &[("{model}", model.dir_name().to_string())],
            self.is_rtl(),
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
                    self.notice = Some(self.s().download_complete.to_string());
                    self.error = None;
                    done = true;
                }
                DownloadEvent::Done(Err(TranscribeError::Cancelled)) => {
                    self.notice = Some(self.s().download_cancelled.to_string());
                    done = true;
                }
                DownloadEvent::Done(Err(e)) => {
                    self.error = Some(self.s().render(
                        self.s().download_failed,
                        &[("{error}", e.to_string())],
                        self.is_rtl(),
                    ));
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
                    self.queue.clear();
                    self.batch_current = 0;
                    self.batch_total = 0;
                    self.pending_source = None;
                    self.live_transcript.clear();
                    self.job_started = None;
                    self.current_duration = None;
                    self.job_model = None;
                    self.error = Some(self.s().worker_exited.to_string());
                    self.notice = None;
                }
                if self.ready_pending() {
                    self.ready = Some((
                        self.model,
                        Err(TranscribeError::Io(
                            self.s().worker_exited_ready_check.to_string(),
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
                    let mut was_cancelled = false;
                    let mut batch_log: Option<String> = None;
                    match result {
                        Ok(transcript) => {
                            if let Some(source) = self.pending_source.take() {
                                self.completed = Some(CompletedJob { source, transcript });
                                self.result_just_shown = true;
                            }
                            self.confirm_target = None;
                            // Spec 19: batch successes auto-save beside
                            // the source (never overwriting) so earlier
                            // items are not lost when the next job's
                            // result replaces the panel.
                            if self.batch_total > 0 {
                                if let Some(done) = &self.completed {
                                    let dest = dest_for(&done.source, "txt");
                                    batch_log = Some(if dest.exists() {
                                        format!("queue: kept existing {}", dest.display())
                                    } else {
                                        match std::fs::write(&dest, render_txt(&done.transcript)) {
                                            Ok(()) => {
                                                format!("queue: saved {}", dest.display())
                                            }
                                            Err(e) => format!(
                                                "queue: could not save {}: {e}",
                                                dest.display()
                                            ),
                                        }
                                    });
                                }
                            }
                        }
                        Err(TranscribeError::Cancelled) => {
                            was_cancelled = true;
                            self.notice = Some(self.s().cancelled_notice.to_string());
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
                    // Spec 19: start the next queued job (if any);
                    // starting clears `completed`/logs, so re-add the
                    // auto-save line afterwards.
                    self.advance_queue(was_cancelled);
                    if let Some(line) = batch_log {
                        self.logs.push(line);
                    }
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
    /// The dialog runs on a background thread (a blocking modal would
    /// freeze the gpui main loop); the result is applied in `poll`
    /// via `drain_browse`, with the egui version's exact notices.
    fn browse_for_file(&mut self, window: &Window) {
        if self.browse_rx.is_some() {
            return;
        }
        let (tx, rx) = channel();
        let (audio_video, audio_only) = (self.s().browse_audio_video, self.s().browse_audio_only);
        // Parent handle for the xdg-portal FileChooser: without it the
        // GTK portal backend cannot associate/present the dialog
        // ("Unhandled parent window type") and the pick hangs forever
        // (verified headless under Xvfb — see gui-clickthrough.md).
        // Raw handles are moved to the dialog thread, like rfd does.
        // NOTE: gpui's inherent `Window::window_handle()` (returns
        // AnyWindowHandle) shadows the trait method — call it fully
        // qualified to get the raw-window-handle trait version.
        use raw_window_handle::HasDisplayHandle as _;
        let parent = match (
            raw_window_handle::HasWindowHandle::window_handle(window),
            window.display_handle(),
        ) {
            (Ok(w), Ok(d)) => Some(ParentHandle {
                window: w.as_raw(),
                display: d.as_raw(),
            }),
            _ => None,
        };
        std::thread::spawn(move || {
            let mut dialog = rfd::FileDialog::new()
                .add_filter(audio_video, &MEDIA_EXTENSIONS)
                .add_filter(audio_only, &AUDIO_EXTENSIONS);
            if let Some(parent) = &parent {
                dialog = dialog.set_parent(parent);
            }
            let picked = dialog.pick_file();
            let _ = tx.send(picked);
        });
        self.browse_rx = Some(rx);
    }

    fn drain_browse(&mut self, cx: &mut Context<Self>) {
        let result = match &self.browse_rx {
            Some(rx) => rx.try_recv(),
            None => return,
        };
        match result {
            Ok(Some(p)) => {
                self.browse_rx = None;
                self.apply_path_text(p.to_string_lossy().into_owned(), cx);
                self.notice = None;
            }
            Ok(None) => {
                self.browse_rx = None;
                self.notice = Some(self.s().no_file_chosen.to_string());
                self.error = None;
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.browse_rx = None;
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
                self.notice = Some(self.s().render(
                    self.s().save_already_exists,
                    &[("{path}", target.display().to_string())],
                    self.is_rtl(),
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
                        self.notice = Some(self.s().render(
                            self.s().saved_to,
                            &[
                                ("{ext}", ext.to_string()),
                                ("{path}", target.display().to_string()),
                            ],
                            self.is_rtl(),
                        ));
                        self.error = None;
                    }
                    Err(e) => {
                        self.error = Some(self.s().render(
                            self.s().could_not_save,
                            &[
                                ("{path}", target.display().to_string()),
                                ("{error}", e.to_string()),
                            ],
                            self.is_rtl(),
                        ));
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
            self.s().render(
                self.s().click_again_overwrite,
                &[("{ext}", ext.to_string())],
                self.is_rtl(),
            )
        } else {
            self.s().render(
                self.s().save_button,
                &[("{ext}", ext.to_string())],
                self.is_rtl(),
            )
        }
    }

    /// Why the Transcribe button is unavailable, shown as a hover hint
    /// so a greyed-out button never leaves the user guessing (Spec 3).
    fn disabled_reason(&self) -> &'static str {
        disabled_reason_for(self.is_busy(), self.ready_ok(), self.s())
    }

    fn copy_transcript(&mut self, cx: &mut Context<Self>) {
        let text = self
            .completed
            .as_ref()
            .map(|c| c.transcript.text.clone())
            .unwrap_or_default();
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.notice = Some(self.s().copy_notice.to_string());
        self.error = None;
    }

    // --- Render sections (same order/copy as the egui layout) ---

    fn header_section(&self, cx: &mut Context<Self>) -> Div {
        let s = self.s();
        let rtl = self.is_rtl();
        let mut header = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .w_full()
            .when(rtl, |this| this.items_end())
            .child(
                div()
                    .text_size(px(22.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(col(tone_ink()))
                    .when(rtl, |this| this.w_full().text_right())
                    .child(s.header_title),
            )
            .child(
                div()
                    .text_color(col(tone_muted()))
                    .when(rtl, |this| this.w_full().text_right())
                    .child(s.header_subtitle),
            );
        if self.mock_mode {
            header = header.child(
                div()
                    .text_color(col(tone_amber_dark()))
                    .when(rtl, |this| this.w_full().text_right())
                    .child(s.mock_banner),
            );
        }
        // Settings gear lives in the main pane (Bugfix: it used to sit
        // on the client titlebar, where users do not expect controls).
        let gear = self.settings_gear(cx);
        div()
            .flex()
            .flex_row()
            .when(rtl, |this| this.flex_row_reverse())
            .items_start()
            .gap(px(8.))
            .w_full()
            .child(div().flex_1().min_w(px(0.)).child(header))
            .child(gear)
    }

    fn step1_section(&self, cx: &mut Context<Self>) -> Div {
        let busy = self.is_busy();
        let s = self.s();
        let rtl = self.is_rtl();
        let top: Div = match self.selected_media() {
            Some(path) => {
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.display().to_string());
                let mut change = button_div("change-file", s.change_file, !busy, false);
                if !busy {
                    change = change.on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, _ev, window, cx| {
                            this.browse_for_file(window);
                            cx.notify();
                        }),
                    );
                }
                div()
                    .flex()
                    .flex_row()
                    .when(rtl, |this| this.flex_row_reverse())
                    .items_center()
                    .justify_between()
                    .gap(px(10.))
                    .w_full()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .flex_1()
                            .min_w(px(0.))
                            .child(
                                div()
                                    .text_size(px(18.))
                                    .text_ellipsis()
                                    .when(rtl, |this| this.text_right())
                                    .child(name),
                            )
                            .child(
                                div()
                                    .text_color(col(tone_muted()))
                                    .text_ellipsis()
                                    .when(rtl, |this| this.text_right())
                                    .child(path.display().to_string()),
                            ),
                    )
                    .child(change)
            }
            None => {
                let mut choose = button_div("choose-file", s.choose_file, !busy, false);
                if !busy {
                    choose = choose.on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, _ev, window, cx| {
                            this.browse_for_file(window);
                            cx.notify();
                        }),
                    );
                }
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(6.))
                    .w_full()
                    .py(px(8.))
                    .child(div().text_size(px(18.)).child(s.drop_here))
                    .child(div().text_color(col(tone_muted())).child(s.or_word))
                    .child(choose)
            }
        };
        // Spec 19: enqueue the current file for batch transcription.
        let can_enqueue = !busy && self.selected_media().is_some();
        let mut add_button = button_div("add-to-queue", s.add_to_queue, can_enqueue, false);
        if can_enqueue {
            add_button = add_button.on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _ev, _window, cx| {
                    this.enqueue_current(cx);
                    cx.notify();
                }),
            );
        }
        let card = card_div(tone_card(), tone_border(), false)
            .child(top)
            .child(
                div()
                    .text_color(col(tone_muted()))
                    .when(rtl, |this| this.w_full().text_right())
                    .child(s.type_path_label),
            )
            .child(self.path_input.clone())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .when(rtl, |this| this.flex_row_reverse())
                    .w_full()
                    .child(add_button),
            );
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .w_full()
            .child(step_title(s.step1_title, rtl))
            .child(card)
    }

    fn options_section(&self, cx: &mut Context<Self>) -> Div {
        let rtl = self.is_rtl();
        let mut header = div()
            .id("options-toggle")
            .flex()
            .flex_row()
            .when(rtl, |this| this.flex_row_reverse())
            .items_center()
            .gap(px(8.))
            .cursor_pointer()
            .child(div().child(if self.options_open {
                "▾"
            } else {
                self.collapsed_chevron()
            }))
            .child(step_title(self.s().options_title, rtl));
        header = header.on_mouse_up(
            MouseButton::Left,
            cx.listener(|this, _ev, _window, cx| {
                this.options_open = !this.options_open;
                cx.notify();
            }),
        );
        let body = if self.options_open {
            Some(self.options_card(cx))
        } else {
            None
        };
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .w_full()
            .child(header)
            .when_some(body, |this, body| this.child(body))
    }

    fn options_card(&self, cx: &mut Context<Self>) -> Div {
        let busy = self.is_busy();
        let s = self.s();
        let rtl = self.is_rtl();
        // The UI-language and Model pickers live in the titlebar
        // settings popover (Spec 16); Options keeps the ASR language
        // and transcript style dropdowns plus word timestamps.
        let mut card = card_div(tone_card(), tone_border(), false)
            .child(self.dropdown_row(
                cx,
                DropdownKind::Language,
                s.language_label,
                if self.lang_code == "auto" {
                    s.auto_detect.to_string()
                } else {
                    self.lang_code.clone()
                },
                "language-dropdown",
            ))
            .child(self.dropdown_row(
                cx,
                DropdownKind::Mode,
                s.mode_label,
                match self.mode {
                    TranscriptMode::Verbatim => s.verbatim_option.to_string(),
                    TranscriptMode::Clean => s.clean_option.to_string(),
                },
                "mode-dropdown",
            ));

        // Word-timestamps checkbox, as in the egui row. (The model
        // cost line lives in the settings popover now, Spec 16.)
        let wt_enabled = self.capabilities.word_timestamps;
        let mut toggle = div()
            .id("word-timestamps-toggle")
            .flex()
            .flex_row()
            .when(rtl, |this| this.flex_row_reverse())
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(18.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(if wt_enabled {
                        col(AMBER)
                    } else {
                        col(tone_border())
                    })
                    .bg(if self.word_timestamps {
                        col(tone_amber_tint())
                    } else {
                        col(tone_card())
                    })
                    .text_size(px(12.))
                    .child(if self.word_timestamps { "✓" } else { "" }),
            )
            .child(
                div()
                    .text_color(if wt_enabled {
                        col(tone_ink())
                    } else {
                        col(tone_muted())
                    })
                    .child(s.word_timestamps_label),
            );
        if wt_enabled && !busy {
            toggle = toggle.cursor_pointer().on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _ev, _window, cx| {
                    this.word_timestamps = !this.word_timestamps;
                    this.persist_settings();
                    cx.notify();
                }),
            );
        } else if !wt_enabled {
            toggle = with_hint(toggle, s.word_timestamps_hint);
        }
        card = card.child(
            div()
                .flex()
                .flex_row()
                .when(rtl, |this| this.flex_row_reverse())
                .flex_wrap()
                .items_center()
                .gap(px(10.))
                .w_full()
                .child(toggle),
        );
        card.when(busy, |this| this.opacity(0.6))
    }

    fn dropdown_row(
        &self,
        cx: &mut Context<Self>,
        kind: DropdownKind,
        label: &'static str,
        selected: String,
        toggle_id: &'static str,
    ) -> Div {
        let busy = self.is_busy();
        let open = self.open_dropdown == Some(kind);
        let rtl = self.is_rtl();
        // Toggle window bounds, refreshed every frame by the column's
        // prepaint listener below; the overlay popup anchors to these
        // (and the outside-click handler tests presses against them).
        let bounds_cell = match kind {
            DropdownKind::Language => self.lang_bounds.clone(),
            DropdownKind::Mode => self.style_bounds.clone(),
        };
        let mut toggle = div()
            .id(toggle_id)
            .flex()
            .flex_row()
            .when(rtl, |this| this.flex_row_reverse().text_right())
            .items_center()
            .justify_between()
            .w_full()
            .px(px(10.))
            .py(px(7.))
            .rounded(px(10.))
            .border_1()
            .border_color(if open { col(AMBER) } else { col(tone_border()) })
            .bg(col(tone_card()))
            .text_color(if busy {
                col(tone_muted())
            } else {
                col(tone_ink())
            })
            .child(selected)
            .child(div().text_color(col(tone_muted())).child("▾"));
        if !busy {
            toggle = toggle
                .cursor_pointer()
                .hover(|s| s.bg(col(tone_card_hover())))
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(move |this, _ev, _window, cx| {
                        this.open_dropdown = if this.open_dropdown == Some(kind) {
                            None
                        } else {
                            Some(kind)
                        };
                        if this.open_dropdown.is_some() {
                            // Mutually exclusive with the settings popover.
                            this.settings_open = false;
                        }
                        cx.notify();
                    }),
                );
        }
        // The column wrapper captures the toggle's window bounds
        // every frame (its first child); the popup itself is a
        // deferred anchored overlay, so content below the toggle
        // does not move (Spec 16).
        let cell = bounds_cell.clone();
        let mut column = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .flex_1()
            .relative()
            .on_children_prepainted(move |bounds, _window, _cx| {
                if let Some(b) = bounds.first() {
                    cell.set(*b);
                }
            })
            .child(toggle);
        if open && !busy {
            let popup = match kind {
                DropdownKind::Language => {
                    let mut rows: Vec<Stateful<Div>> = Vec::new();
                    let mut values: Vec<(String, String)> =
                        vec![("auto".to_string(), self.s().auto_detect.to_string())];
                    for code in Language::SUPPORTED {
                        values.push((code.to_string(), code.to_string()));
                    }
                    for (value, text) in values {
                        let selected = self.lang_code == value;
                        let id = format!("language-{value}");
                        let row_value = value.clone();
                        let row = option_row(id, &text, selected, rtl).on_mouse_up(
                            MouseButton::Left,
                            cx.listener(move |this, _ev, _window, cx| {
                                this.lang_code = row_value.clone();
                                this.persist_settings();
                                this.open_dropdown = None;
                                cx.notify();
                            }),
                        );
                        rows.push(row);
                    }
                    div()
                        .id("language-options")
                        .h(px(180.))
                        .overflow_y_scroll()
                        .track_scroll(&self.options_scroll)
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .w_full()
                        .bg(col(tone_card()))
                        .border_1()
                        .border_color(col(tone_border()))
                        .rounded(px(10.))
                        .p(px(4.))
                        .shadow_md()
                        .children(rows)
                }
                DropdownKind::Mode => {
                    let verbatim = option_row(
                        "mode-verbatim",
                        self.s().verbatim_option,
                        self.mode == TranscriptMode::Verbatim,
                        rtl,
                    )
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _window, cx| {
                            this.mode = TranscriptMode::Verbatim;
                            this.persist_settings();
                            this.open_dropdown = None;
                            cx.notify();
                        }),
                    );
                    let clean = option_row(
                        "mode-clean",
                        self.s().clean_option,
                        self.mode == TranscriptMode::Clean,
                        rtl,
                    )
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _window, cx| {
                            this.mode = TranscriptMode::Clean;
                            this.persist_settings();
                            this.open_dropdown = None;
                            cx.notify();
                        }),
                    );
                    div()
                        .id("mode-options")
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .bg(col(tone_card()))
                        .border_1()
                        .border_color(col(tone_border()))
                        .rounded(px(10.))
                        .p(px(4.))
                        .shadow_md()
                        .child(verbatim)
                        .child(clean)
                }
            };
            // Match the toggle's width (the in-flow card used to
            // stretch to the column width).
            let target = bounds_cell.get();
            let popup_width = f32::from(target.size.width);
            let popup = if popup_width > 0.0 {
                popup.w(px(popup_width))
            } else {
                popup
            };
            let popup_cell = self.dropdown_popup_bounds.clone();
            let popup = div()
                .on_children_prepainted(move |bounds, _window, _cx| {
                    if let Some(b) = bounds.first() {
                        popup_cell.set(*b);
                    }
                })
                .child(popup);
            let (attach_corner, anchor_corner) = if rtl {
                (Anchor::BottomRight, Anchor::TopRight)
            } else {
                (Anchor::BottomLeft, Anchor::TopLeft)
            };
            column = column.child(
                deferred(
                    anchored()
                        .attach(target, attach_corner)
                        .anchor(anchor_corner)
                        .offset(point(px(0.), px(4.)))
                        .snap_to_window_with_margin(px(8.))
                        .child(popup),
                )
                .with_priority(1),
            );
        }
        div()
            .flex()
            .flex_row()
            .when(rtl, |this| this.flex_row_reverse())
            .items_start()
            .gap(px(10.))
            .w_full()
            .child(
                div()
                    .w(px(118.))
                    .flex_none()
                    .pt(px(6.))
                    .when(rtl, |this| this.text_right())
                    .child(label),
            )
            .child(column)
    }

    /// Pending batch files (Spec 19): one row per queued path with a
    /// remove button. Only rendered when the queue is non-empty.
    fn queue_section(&self, cx: &mut Context<Self>) -> Div {
        let s = self.s();
        let rtl = self.is_rtl();
        let mut card = card_div(tone_card(), tone_border(), false);
        for (i, path) in self.queue.iter().enumerate() {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string());
            let id = format!("queue-remove-{i}");
            let mut remove = button_div(&id, "×", true, false);
            remove = with_hint(remove, s.remove_from_queue).on_mouse_up(
                MouseButton::Left,
                cx.listener(move |this, _ev, _window, cx| {
                    if i < this.queue.len() {
                        this.queue.remove(i);
                    }
                    cx.notify();
                }),
            );
            card = card.child(
                div()
                    .flex()
                    .flex_row()
                    .when(rtl, |this| this.flex_row_reverse())
                    .items_center()
                    .gap(px(8.))
                    .w_full()
                    .child(
                        div()
                            .text_color(col(tone_muted()))
                            .child(format!("{}.", i + 1)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .text_ellipsis()
                            .when(rtl, |this| this.text_right())
                            .child(name),
                    )
                    .child(remove),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .w_full()
            .child(step_title(s.queue_title, rtl))
            .child(card)
    }

    fn step2_section(&self, cx: &mut Context<Self>) -> Div {
        let busy = self.is_busy();
        let s = self.s();
        let rtl = self.is_rtl();
        let mut card = card_div(tone_card(), tone_border(), false);

        if self.ready_pending() {
            card = card.child(
                div()
                    .flex()
                    .flex_row()
                    .when(rtl, |this| this.flex_row_reverse().text_right())
                    .items_center()
                    .gap(px(8.))
                    .w_full()
                    .child(s.checking_everything_ready),
            );
        } else if let Some((_, Err(e))) = &self.ready {
            let downloadable = repairable_by_download(e);
            card = card.child(
                div()
                    .text_color(col(tone_error_text()))
                    .when(rtl, |this| this.text_right())
                    .child(s.render(
                        s.not_ready_yet,
                        &[
                            ("{error}", e.to_string()),
                            ("{path}", self.store.cache_root().display().to_string()),
                        ],
                        rtl,
                    )),
            );
            // Repair is also offered for a corrupt installed
            // binary that fails its probe (Spec 2 AC4).
            if downloadable && !self.mock_mode {
                let mut row = div()
                    .flex()
                    .flex_row()
                    .when(rtl, |this| this.flex_row_reverse())
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.));
                let mut download = button_div(
                    "download-missing",
                    s.render(
                        s.download_missing_button,
                        &[
                            ("{model}", self.model.dir_name().to_string()),
                            ("{cost}", model_cost_text(self.model, s)),
                        ],
                        rtl,
                    ),
                    !busy,
                    false,
                );
                if !busy {
                    download = download.on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _window, cx| {
                            this.start_download();
                            cx.notify();
                        }),
                    );
                }
                row = row.child(download);
                if self.is_downloading() {
                    let mut cancel =
                        button_div("cancel-download-ready", s.cancel_download, true, false);
                    cancel = cancel.on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _window, cx| {
                            this.cancel_download();
                            cx.notify();
                        }),
                    );
                    row = row.child(cancel);
                }
                card = card.child(row);
            }
        } else if self.ready_ok() {
            card = card.child(
                div()
                    .text_color(col(tone_muted()))
                    .when(rtl, |this| this.text_right())
                    .child(s.ready_to_transcribe),
            );
        }
        // Exactly one banner at a time: error wins.
        if let Some(err) = &self.error {
            card = card.child(
                div()
                    .text_color(col(tone_error_text()))
                    .when(rtl, |this| this.text_right())
                    .child(err.clone()),
            );
        } else if let Some(note) = &self.notice {
            card = card.child(
                div()
                    .text_color(col(tone_ok_text()))
                    .when(rtl, |this| this.text_right())
                    .child(note.clone()),
            );
        }

        if self.is_downloading() {
            let mut cancel = button_div("cancel-download", s.cancel_download, true, false);
            cancel = cancel.on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _ev, _window, cx| {
                    this.cancel_download();
                    cx.notify();
                }),
            );
            card = card.child(
                div()
                    .flex()
                    .flex_row()
                    .when(rtl, |this| this.flex_row_reverse())
                    .items_center()
                    .gap(px(8.))
                    .child(s.downloading_hint)
                    .child(cancel),
            );
        } else if let RunState::Running { stage, .. } = &self.state {
            // Spec 19: batch runs prefix the stage label with the
            // localized queue position.
            let stage_text = stage_label_local(stage.as_ref(), s, rtl);
            let label = if self.batch_total > 0 {
                s.render(
                    s.queue_progress,
                    &[
                        ("{current}", self.batch_current.to_string()),
                        ("{total}", self.batch_total.to_string()),
                        ("{label}", stage_text),
                    ],
                    rtl,
                )
            } else {
                stage_text
            };
            let elapsed = self.job_started.map(|t| t.elapsed()).unwrap_or_default();
            // Spec 11: the same expected-total model drives both the
            // bar and the remaining label, so they can never contradict.
            let expected = match (self.current_duration, self.job_model) {
                (Some(d), Some(m)) => Some(expected_total_seconds(d, m)),
                _ => None,
            };
            // Stage-mapped progress (Spec 9): moves honestly, never
            // fakes a precise percent.
            let frac = progress_fraction(stage.as_ref(), elapsed, expected);
            let mut row = div()
                .flex()
                .flex_row()
                .when(rtl, |this| this.flex_row_reverse())
                .items_center()
                .gap(px(8.))
                .w_full()
                .child(s.render(
                    s.progress_line,
                    &[
                        ("{label}", label),
                        ("{elapsed}", elapsed_label_local(s, elapsed, rtl)),
                    ],
                    rtl,
                ));
            if let Some(remaining) = remaining_label_local(s, elapsed, expected, rtl) {
                row = row.child(div().text_color(col(tone_muted())).child(remaining));
            }
            let mut cancel = button_div("cancel-job", s.cancel_job, true, false);
            cancel = cancel.on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _ev, _window, cx| {
                    this.cancel_job();
                    cx.notify();
                }),
            );
            row = row.child(div().flex_1()).child(cancel);
            card = card
                .child(
                    div()
                        .w_full()
                        .h(px(12.))
                        .rounded(px(6.))
                        .when(rtl, |this| this.flex().flex_row_reverse())
                        .bg(col(tone_amber_tint()))
                        .child(
                            div()
                                .h_full()
                                .w(relative(frac))
                                .rounded(px(6.))
                                .bg(col(AMBER)),
                        ),
                )
                .child(row);
        } else {
            let can_start = !busy
                && self.ready_ok()
                && (!self.queue.is_empty() || self.selected_media().is_some());
            let mut button = button_div("transcribe", s.transcribe_button, can_start, true)
                .w_full()
                .h(px(44.));
            if can_start {
                button = button.on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|this, _ev, _window, cx| {
                        this.start_job();
                        cx.notify();
                    }),
                );
            } else {
                button = with_hint(button, self.disabled_reason());
            }
            card = card.child(button);
        }
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .w_full()
            .child(step_title(s.step2_title, rtl))
            .child(card)
    }

    /// Custom visible scrollbar overlay (gpui draws no native
    /// scrollbar for overflow containers): a slim track on the
    /// right edge with a draggable thumb sized/positioned from the
    /// `ScrollHandle`. Returns `None` when nothing can scroll.
    fn scrollbar(
        &self,
        kind: ScrollKind,
        handle: ScrollHandle,
        viewport_h: f32,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let max_mag = f32::from(handle.max_offset().y);
        if max_mag <= 0.5 || viewport_h <= 0.0 {
            return None;
        }
        let total = viewport_h + max_mag;
        let thumb_h = (viewport_h * viewport_h / total).clamp(24.0, viewport_h);
        let frac = (-f32::from(handle.offset().y) / max_mag).clamp(0.0, 1.0);
        let thumb_top = (viewport_h - thumb_h) * frac;
        let thumb_id: &'static str = match kind {
            ScrollKind::Main => "main-scrollbar-thumb",
            ScrollKind::Result => "result-scrollbar-thumb",
            ScrollKind::Log => "log-scrollbar-thumb",
        };
        let drag_handle = handle.clone();
        let thumb = div()
            .id(thumb_id)
            .mt(px(thumb_top))
            .h(px(thumb_h))
            .w_full()
            .rounded(px(5.))
            .bg(col(tone_muted()))
            .opacity(0.45)
            .cursor_pointer()
            .hover(|style| style.opacity(0.8))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, _window, _cx| {
                    this.scroll_drag = Some((
                        kind,
                        ev.position.y,
                        -drag_handle.offset().y,
                        viewport_h,
                        f32::from(drag_handle.max_offset().y),
                    ));
                }),
            );
        Some(
            div()
                .absolute()
                .right(px(4.))
                .top(px(0.))
                .h(px(viewport_h))
                .w(px(10.))
                .rounded(px(5.))
                .bg(col(tone_border()))
                .opacity(0.5)
                .child(thumb),
        )
    }

    /// While a scrollbar thumb is dragged, map the mouse's vertical
    /// travel onto the scrollable range (track px -> scroll px).
    fn apply_scroll_drag(&mut self, y: Pixels) {
        let Some((kind, start_y, start_mag, track_h, max_mag)) = self.scroll_drag else {
            return;
        };
        let scale = if track_h > 0.0 {
            max_mag / track_h
        } else {
            0.0
        };
        let mag = (f32::from(start_mag) + f32::from(y - start_y) * scale).clamp(0.0, max_mag);
        let handle = match kind {
            ScrollKind::Main => &self.main_scroll,
            ScrollKind::Result => &self.result_scroll,
            ScrollKind::Log => &self.log_scroll,
        };
        handle.set_offset(point(px(0.), px(-mag)));
    }

    /// Settings popover card (Spec 16): UI language rows, model rows
    /// and the model cost line, shown as a deferred anchored overlay
    /// under the titlebar gear. Selections apply immediately and
    /// close the popover; rows are inert while busy.
    fn settings_popover(&self, cx: &mut Context<Self>) -> Div {
        let busy = self.is_busy();
        let s = self.s();
        let rtl = self.is_rtl();
        let section_label = |text: &'static str| {
            div()
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(col(tone_muted()))
                .when(rtl, |this| this.w_full().text_right())
                .child(text)
        };

        let mut lang_rows: Vec<Stateful<Div>> = Vec::new();
        for lang in [UiLang::En, UiLang::Ar, UiLang::Tr] {
            let id = match lang {
                UiLang::En => "settings-language-en",
                UiLang::Ar => "settings-language-ar",
                UiLang::Tr => "settings-language-tr",
            };
            let mut row = option_row(id, lang.label(), self.ui_lang == lang, rtl);
            if !busy {
                row = row.on_mouse_up(
                    MouseButton::Left,
                    cx.listener(move |this, _ev, window, cx| {
                        this.ui_lang = lang;
                        let placeholder = crate::i18n::path_placeholder(this.ui_lang);
                        let input = this.path_input.clone();
                        input.update(cx, |input, cx| {
                            input.set_placeholder(placeholder, cx);
                        });
                        window.set_window_title(this.s().app_title);
                        this.last_window_title = this.s().app_title;
                        this.persist_settings();
                        this.settings_open = false;
                        cx.notify();
                    }),
                );
            }
            lang_rows.push(row);
        }

        let mut nano = option_row(
            "settings-model-nano",
            &model_display_label(ModelSize::Nano, s, rtl),
            self.model == ModelSize::Nano,
            rtl,
        );
        if !busy {
            nano = nano.on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _ev, _window, cx| {
                    if this.model != ModelSize::Nano {
                        this.model = ModelSize::Nano;
                        this.refresh_ready();
                        this.persist_settings();
                    }
                    this.settings_open = false;
                    cx.notify();
                }),
            );
        }
        let mut full = option_row(
            "settings-model-full",
            &model_display_label(ModelSize::Full, s, rtl),
            self.model == ModelSize::Full,
            rtl,
        );
        if !busy {
            full = full.on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _ev, _window, cx| {
                    if this.model != ModelSize::Full {
                        this.model = ModelSize::Full;
                        this.refresh_ready();
                        this.persist_settings();
                    }
                    this.settings_open = false;
                    cx.notify();
                }),
            );
        }

        // Appearance rows (Spec 20): apply immediately + persist.
        let mut theme_rows: Vec<Stateful<Div>> = Vec::new();
        for (theme, id, label) in [
            (Theme::Light, "settings-theme-light", s.theme_light),
            (Theme::Dark, "settings-theme-dark", s.theme_dark),
        ] {
            let mut row = option_row(id, label, self.theme == theme, rtl);
            if !busy {
                row = row.on_mouse_up(
                    MouseButton::Left,
                    cx.listener(move |this, _ev, _window, cx| {
                        this.theme = theme;
                        set_dark_mode(theme == Theme::Dark);
                        this.persist_settings();
                        this.settings_open = false;
                        cx.notify();
                    }),
                );
            }
            theme_rows.push(row);
        }

        // Backend rows (Spec 21): flip the shared selector the
        // worker's SwitchingTranscriber reads per job.
        let server_selected = self.use_server.load(std::sync::atomic::Ordering::Relaxed);
        let mut backend_rows: Vec<Stateful<Div>> = Vec::new();
        for (use_server, id, label) in [
            (false, "settings-backend-cli", s.backend_cli),
            (true, "settings-backend-server", s.backend_server),
        ] {
            let mut row = option_row(id, label, server_selected == use_server, rtl);
            if !busy {
                row = row.on_mouse_up(
                    MouseButton::Left,
                    cx.listener(move |this, _ev, _window, cx| {
                        this.use_server
                            .store(use_server, std::sync::atomic::Ordering::Relaxed);
                        this.persist_settings();
                        this.settings_open = false;
                        // Re-probe readiness through the new backend
                        // (selecting Server warms its model server).
                        this.refresh_ready();
                        cx.notify();
                    }),
                );
            }
            backend_rows.push(row);
        }

        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .w(px(300.))
            .bg(col(tone_card()))
            .border_1()
            .border_color(col(tone_border()))
            .rounded(px(10.))
            .p(px(12.))
            .shadow_md()
            .when(busy, |this| this.opacity(0.6))
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .when(rtl, |this| this.w_full().text_right())
                    .child(s.settings_title),
            )
            .child(section_label(s.ui_language))
            .children(lang_rows)
            .child(div().w_full().h(px(1.)).bg(col(tone_border())))
            .child(section_label(s.model_label))
            .child(nano)
            .child(full)
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(col(tone_muted()))
                    .when(rtl, |this| this.w_full().text_right())
                    .child(s.render(
                        s.model_cost_line,
                        &[
                            ("{model}", self.model.dir_name().to_string()),
                            ("{cost}", model_cost_text(self.model, s)),
                        ],
                        rtl,
                    )),
            )
            .child(div().w_full().h(px(1.)).bg(col(tone_border())))
            .child(section_label(s.theme_label))
            .children(theme_rows)
            .child(div().w_full().h(px(1.)).bg(col(tone_border())))
            .child(section_label(s.backend_label))
            .children(backend_rows)
    }

    /// Settings gear button (Spec 16, relocated into the main pane by
    /// the locale/titlebar bugfix): sits at the trailing edge of the
    /// heading row — right in LTR, left in RTL. Its wrapper captures
    /// gear bounds every frame and hosts the deferred anchored
    /// settings popover.
    fn settings_gear(&self, cx: &mut Context<Self>) -> Div {
        let busy = self.is_busy();
        let rtl = self.is_rtl();
        let mut gear = div()
            .id("settings-gear")
            .flex()
            .items_center()
            .justify_center()
            .w(px(34.))
            .h(px(34.))
            .rounded(px(8.))
            .text_color(col(tone_muted()))
            .when(busy, |this| this.opacity(0.55))
            .when(!busy, |this| {
                this.cursor_pointer()
                    .hover(|style| style.bg(col(tone_card_hover())))
            })
            .child(
                svg()
                    .data(GEAR_SVG)
                    .size(px(18.))
                    .text_color(col(tone_muted())),
            );
        if !busy {
            gear = gear.on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _ev, _window, cx| {
                    this.settings_open = !this.settings_open;
                    if this.settings_open {
                        // Mutually exclusive with the overlay dropdowns.
                        this.open_dropdown = None;
                    }
                    cx.notify();
                }),
            );
        }
        gear = with_hint(gear, self.s().settings_title);
        let gear_cell = self.gear_bounds.clone();
        let mut gear_wrapper = div()
            .relative()
            .on_children_prepainted(move |bounds, _window, _cx| {
                if let Some(b) = bounds.first() {
                    gear_cell.set(*b);
                }
            })
            .child(gear);
        if self.settings_open {
            let (attach_corner, anchor_corner) = if rtl {
                (Anchor::BottomLeft, Anchor::TopLeft)
            } else {
                (Anchor::BottomRight, Anchor::TopRight)
            };
            let popover_cell = self.settings_popup_bounds.clone();
            let popover = div()
                .on_children_prepainted(move |bounds, _window, _cx| {
                    if let Some(b) = bounds.first() {
                        popover_cell.set(*b);
                    }
                })
                .child(self.settings_popover(cx));
            gear_wrapper = gear_wrapper.child(
                deferred(
                    anchored()
                        .attach(self.gear_bounds.get(), attach_corner)
                        .anchor(anchor_corner)
                        .offset(point(px(0.), px(6.)))
                        .snap_to_window_with_margin(px(8.))
                        .child(popover),
                )
                .with_priority(2),
            );
        }
        gear_wrapper
    }

    /// Client-drawn titlebar (Linux `WindowDecorations::Client`):
    /// the draggable bar with the window controls. Named "titlebar"
    /// in UI lore — the strip holding the title plus minimize /
    /// maximize / close buttons. Dragging it moves the window
    /// (`start_window_move`); double-click toggles maximize.
    fn titlebar_section(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let rtl = self.is_rtl();
        let mut bar = div()
            .id("titlebar")
            .flex()
            .flex_row()
            .when(rtl, |this| this.flex_row_reverse())
            .items_center()
            .gap(px(8.))
            .w_full()
            .h(px(34.))
            .px(px(14.))
            .bg(col(tone_titlebar()))
            .shadow_sm()
            .border_b_1()
            .border_color(col(tone_border()))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_this, ev: &MouseDownEvent, window, _cx| {
                    if ev.click_count == 2 {
                        window.zoom_window();
                    } else {
                        window.start_window_move();
                    }
                }),
            )
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .text_size(px(13.))
                    .text_color(col(tone_muted()))
                    .when(rtl, |this| this.text_right())
                    .child(self.s().app_title),
            )
            .child(div().flex_1());
        // Window-control buttons are ours to draw under client
        // decorations (Linux); macOS/Windows draw system captions.
        #[cfg(target_os = "linux")]
        {
            let min_btn = div()
                .id("window-minimize")
                .flex()
                .items_center()
                .justify_center()
                .w(px(36.))
                .h(px(28.))
                .rounded(px(6.))
                .cursor_pointer()
                .hover(|style| style.bg(col(tone_card_hover())))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|_this, _ev, _window, cx| cx.stop_propagation()),
                )
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|_this, _ev, window, _cx| window.minimize_window()),
                )
                .child("\u{2013}");
            let max_btn = div()
                .id("window-maximize")
                .flex()
                .items_center()
                .justify_center()
                .w(px(36.))
                .h(px(28.))
                .rounded(px(6.))
                .cursor_pointer()
                .hover(|style| style.bg(col(tone_card_hover())))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|_this, _ev, _window, cx| cx.stop_propagation()),
                )
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|_this, _ev, window, _cx| window.zoom_window()),
                )
                .child("\u{25A1}");
            let close_btn = div()
                .id("window-close")
                .flex()
                .items_center()
                .justify_center()
                .w(px(36.))
                .h(px(28.))
                .rounded(px(6.))
                .cursor_pointer()
                .hover(|style| {
                    style
                        .bg(col(tone_error_text()))
                        .text_color(col(tone_card()))
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|_this, _ev, _window, cx| cx.stop_propagation()),
                )
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|_this, _ev, _window, cx| cx.quit()),
                )
                .child("\u{00D7}");
            bar = bar.child(min_btn).child(max_btn).child(close_btn);
        }
        bar
    }

    fn result_section(&self, cx: &mut Context<Self>) -> Div {
        let s = self.s();
        let rtl = self.is_rtl();
        let (source_text, transcript_text) = match &self.completed {
            Some(done) => (
                s.render(
                    s.transcribed_from,
                    &[("{path}", done.source.display().to_string())],
                    rtl,
                ),
                done.transcript.text.clone(),
            ),
            None => (String::new(), String::new()),
        };
        let mut copy = button_div("copy-text", s.copy_text, true, false);
        copy = copy.on_mouse_up(
            MouseButton::Left,
            cx.listener(|this, _ev, _window, cx| {
                this.copy_transcript(cx);
                cx.notify();
            }),
        );
        let mut row = div()
            .flex()
            .flex_row()
            .when(rtl, |this| this.flex_row_reverse())
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .w_full()
            .child(copy)
            .child(div().child(s.save_as));
        let can_save = !self.is_running() && self.completed.is_some();
        for ext in ["txt", "srt", "vtt"] {
            let id = match ext {
                "txt" => "save-txt",
                "srt" => "save-srt",
                _ => "save-vtt",
            };
            let mut button = button_div(id, self.save_label(ext), can_save, false);
            if can_save {
                button = button.on_mouse_up(
                    MouseButton::Left,
                    cx.listener(move |this, _ev, _window, cx| {
                        this.save_completed(ext);
                        cx.notify();
                    }),
                );
            }
            row = row.child(button);
        }
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .w_full()
            .child(step_title(s.result_title, rtl))
            .child(
                card_div(tone_card(), AMBER, true)
                    .child(
                        div()
                            .text_color(col(tone_muted()))
                            .when(rtl, |this| this.w_full().text_right())
                            .child(source_text),
                    )
                    .child({
                        let bar = self.scrollbar(
                            ScrollKind::Result,
                            self.result_scroll.clone(),
                            160.0,
                            cx,
                        );
                        div()
                            .relative()
                            .w_full()
                            .h(px(160.))
                            .child(
                                div()
                                    .id("transcript-scroll")
                                    .h_full()
                                    .overflow_y_scroll()
                                    .track_scroll(&self.result_scroll)
                                    .w_full()
                                    // Logical order; shaping is display-only in
                                    // gpui (cosmic-text), saved text is untouched.
                                    // Alignment follows the UI direction only.
                                    .child(
                                        div()
                                            .when(rtl, |this| this.w_full().text_right())
                                            .child(transcript_text),
                                    ),
                            )
                            .when_some(bar, |this, bar| this.child(bar))
                    })
                    .child(row),
            )
    }

    fn details_section(&self, cx: &mut Context<Self>) -> Div {
        let rtl = self.is_rtl();
        let mut header = div()
            .id("details-toggle")
            .flex()
            .flex_row()
            .when(rtl, |this| this.flex_row_reverse())
            .items_center()
            .gap(px(8.))
            .cursor_pointer()
            .child(div().child(if self.details_open {
                "▾"
            } else {
                self.collapsed_chevron()
            }))
            .child(
                div()
                    .when(rtl, |this| this.text_right())
                    .child(self.s().details_title),
            );
        header = header.on_mouse_up(
            MouseButton::Left,
            cx.listener(|this, _ev, _window, cx| {
                this.details_open = !this.details_open;
                cx.notify();
            }),
        );
        let mut section = div().flex().flex_col().gap(px(6.)).w_full().child(header);
        if self.details_open {
            section = section.child(
                div()
                    .text_color(col(tone_muted()))
                    .when(rtl, |this| this.w_full().text_right())
                    .child(self.s().details_hint),
            );
            if !self.logs.is_empty() {
                let mut lines = div().flex().flex_col().w_full();
                for line in &self.logs {
                    lines = lines.child(div().child(line.clone()));
                }
                let bar = self.scrollbar(ScrollKind::Log, self.log_scroll.clone(), 100.0, cx);
                section = section.child(
                    div()
                        .relative()
                        .w_full()
                        .h(px(100.))
                        .child(
                            div()
                                .id("log-scroll")
                                .h_full()
                                .overflow_y_scroll()
                                .track_scroll(&self.log_scroll)
                                .w_full()
                                .child(lines),
                        )
                        .when_some(bar, |this, bar| this.child(bar)),
                );
            }
        }
        section
    }
}

impl Drop for TranscribeView {
    fn drop(&mut self) {
        // Belt-and-braces with `on_app_quit` (see constructor): cancel
        // in-flight work instead of orphaning child processes, then
        // ask the worker to stop (its own `Drop` does the same).
        self.cancel_job();
        self.cancel_download();
        self.worker.shutdown();
    }
}

impl Render for TranscribeView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Once-only scroll to the result (egui scrolled the card to
        // centre); stick the log panel to its bottom while open, as
        // egui's `stick_to_bottom(true)` did.
        if self.result_just_shown {
            self.result_just_shown = false;
            self.main_scroll.scroll_to_bottom();
        }
        if self.details_open {
            self.log_scroll.scroll_to_bottom();
        }

        let current_title = self.s().app_title;
        if self.last_window_title != current_title {
            self.last_window_title = current_title;
            window.set_window_title(current_title);
        }
        self.main_max_seen = f32::from(self.main_scroll.max_offset().y);
        self.result_max_seen = f32::from(self.result_scroll.max_offset().y);
        self.log_max_seen = f32::from(self.log_scroll.max_offset().y);
        let titlebar = self.titlebar_section(cx);
        let header = self.header_section(cx);
        let step1 = self.step1_section(cx);
        let options = self.options_section(cx);
        let queue = if self.queue.is_empty() {
            None
        } else {
            Some(self.queue_section(cx))
        };
        let step2 = self.step2_section(cx);
        let result = if self.completed.is_some() {
            Some(self.result_section(cx))
        } else {
            None
        };
        let details = self.details_section(cx);

        // Main scrollbar geometry: the scroll viewport is the window
        // height minus the 34px titlebar.
        let main_viewport_h = (f32::from(window.viewport_size().height) - 34.0).max(80.0);
        let main_bar = self.scrollbar(
            ScrollKind::Main,
            self.main_scroll.clone(),
            main_viewport_h,
            cx,
        );

        // The whole page scrolls as one: at the minimum window height
        // every step stays reachable (Spec 3 fix batch).
        div()
            .id("app-root")
            .flex()
            .flex_col()
            .size_full()
            .bg(col(tone_cream()))
            .font(base_font())
            .text_size(px(15.))
            .text_color(col(tone_ink()))
            // Drag-and-drop a media file anywhere onto the window.
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _window, cx| {
                // Spec 19: media drops enqueue (all of them); when
                // nothing enqueued, the first path fills the field
                // exactly as before.
                let mut enqueued: Vec<std::path::PathBuf> = Vec::new();
                for p in paths.paths() {
                    let is_media = p
                        .extension()
                        .map(|e| {
                            let ext = e.to_string_lossy().to_lowercase();
                            MEDIA_EXTENSIONS.contains(&ext.as_str())
                        })
                        .unwrap_or(false);
                    if is_media && queue_add(&mut this.queue, p.clone()) {
                        enqueued.push(p.clone());
                    }
                }
                if enqueued.is_empty() {
                    if let Some(first) = paths.paths().first() {
                        let text = first.to_string_lossy().into_owned();
                        this.apply_path_text(text, cx);
                    }
                } else {
                    let first_name = enqueued[0]
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| enqueued[0].display().to_string());
                    let name = if enqueued.len() > 1 {
                        format!("{first_name} +{}", enqueued.len() - 1)
                    } else {
                        first_name
                    };
                    this.notice = Some(this.s().render(
                        this.s().queue_added,
                        &[("{name}", name)],
                        this.is_rtl(),
                    ));
                    this.error = None;
                }
                cx.notify();
            }))
            // Outside-click dismissal for the settings popover and
            // the overlay dropdowns (Spec 16): a press outside the
            // gear / the open toggle and outside the open popup card
            // closes them. Presses on those bounds are left alone so
            // the toggle's own mouse-up handler can toggle state.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, _window, cx| {
                    let position = ev.position;
                    let mut changed = false;
                    if this.settings_open
                        && !this.gear_bounds.get().contains(&position)
                        && !this.settings_popup_bounds.get().contains(&position)
                    {
                        this.settings_open = false;
                        changed = true;
                    }
                    if let Some(kind) = this.open_dropdown {
                        let toggle_bounds = match kind {
                            DropdownKind::Language => this.lang_bounds.get(),
                            DropdownKind::Mode => this.style_bounds.get(),
                        };
                        if !toggle_bounds.contains(&position)
                            && !this.dropdown_popup_bounds.get().contains(&position)
                        {
                            this.open_dropdown = None;
                            changed = true;
                        }
                    }
                    if changed {
                        cx.notify();
                    }
                }),
            )
            // Scrollbar-thumb dragging (move/up bubble up to the root).
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _window, cx| {
                if this.scroll_drag.is_some() {
                    this.apply_scroll_drag(ev.position.y);
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _ev: &MouseUpEvent, _window, cx| {
                    if this.scroll_drag.take().is_some() {
                        cx.notify();
                    }
                }),
            )
            .child(titlebar)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h(px(0.))
                    .w_full()
                    .child(
                        div()
                            .id("main-scroll")
                            .overflow_y_scroll()
                            .track_scroll(&self.main_scroll)
                            .size_full()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(16.))
                                    .p(px(18.))
                                    .w_full()
                                    .child(header)
                                    .child(step1)
                                    .child(options)
                                    .when_some(queue, |this, queue| this.child(queue))
                                    .child(step2)
                                    .when_some(result, |this, result| this.child(result))
                                    .child(details),
                            ),
                    )
                    .when_some(main_bar, |this, bar| this.child(bar)),
            )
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

/// Add `path` to the batch queue (Spec 19); returns false when the
/// exact path is already queued.
fn queue_add(queue: &mut Vec<PathBuf>, path: PathBuf) -> bool {
    if queue.contains(&path) {
        false
    } else {
        queue.push(path);
        true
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
fn model_cost_text(size: ModelSize, strings: &Strings) -> String {
    let total: u64 = model_spec(size).files.iter().map(|f| f.size).sum();
    let gb = total as f64 / 1_000_000_000.0;
    let ram = match size {
        ModelSize::Nano => strings.nano_ram,
        ModelSize::Full => strings.full_ram,
    };
    fill(
        strings.model_cost,
        &[("{gb}", format!("{gb:.1}")), ("{ram}", ram.to_string())],
    )
}

/// Model picker label in the selected UI language (Nano/Full and the
/// parameter counts are proper nouns/numbers and stay as-is).
fn model_display_label(size: ModelSize, strings: &Strings, rtl: bool) -> String {
    let label = match size {
        ModelSize::Nano => strings.model_nano_label,
        ModelSize::Full => strings.model_full_label,
    };
    crate::i18n::isolate(label, rtl)
}

/// Stage label in the selected UI language (Spec 13): the lib
/// `progress::stage_label` strings are shared with tests, so the view
/// maps the stage itself; the EN output is identical to the lib's.
fn stage_label_local(stage: Option<&Stage>, strings: &Strings, rtl: bool) -> String {
    match stage {
        Some(Stage::ExtractingAudio) => strings.stage_extracting.to_string(),
        Some(Stage::LoadingModel(model)) => strings.render(
            strings.stage_loading,
            &[("{model}", model.dir_name().to_string())],
            rtl,
        ),
        Some(Stage::Transcribing) => strings.stage_transcribing.to_string(),
        Some(Stage::Done) => strings.stage_done.to_string(),
        None => String::new(),
    }
}

/// Elapsed label (`45s elapsed` / `1:05 elapsed` in EN) in the selected
/// UI language; same values as the lib `format_elapsed`.
fn elapsed_label_local(strings: &Strings, elapsed: Duration, rtl: bool) -> String {
    let secs = elapsed.as_secs();
    if secs < 60 {
        strings.render(
            strings.elapsed_seconds,
            &[("{secs}", secs.to_string())],
            rtl,
        )
    } else {
        strings.render(
            strings.elapsed_minutes,
            &[
                ("{minutes}", (secs / 60).to_string()),
                ("{seconds}", format!("{:02}", secs % 60)),
            ],
            rtl,
        )
    }
}

/// Remaining estimate (`~m:ss left (estimate)` / `Finishing…` in EN) in
/// the selected UI language; same values as the lib `format_remaining`.
fn remaining_label_local(
    strings: &Strings,
    elapsed: Duration,
    expected: Option<f64>,
    rtl: bool,
) -> Option<String> {
    let expected = expected?;
    if elapsed.as_secs_f64() >= expected {
        return Some(strings.finishing.to_string());
    }
    let remaining_secs = (expected - elapsed.as_secs_f64()).ceil() as u64;
    Some(strings.render(
        strings.remaining_estimate,
        &[
            ("{minutes}", (remaining_secs / 60).to_string()),
            ("{seconds}", format!("{:02}", remaining_secs % 60)),
        ],
        rtl,
    ))
}

/// Why the Transcribe button is unavailable (free-function form so the
/// pinned strings can be tested without a window/context).
fn disabled_reason_for(busy: bool, ready_ok: bool, strings: &Strings) -> &'static str {
    if busy {
        strings.disabled_busy
    } else if !ready_ok {
        strings.disabled_not_ready
    } else {
        strings.disabled_choose_file
    }
}

// ---------------------------------------------------------------------------
// Small gpui building blocks (egui's frames/buttons, ported).
// ---------------------------------------------------------------------------

/// A white card with a soft sand border — the building block for the
/// three guided steps and the result area (Spec 3/11). `strong` selects
/// the 2px border gpui exposes for the result card's amber edge
/// (egui drew 1.5px; gpui's helpers are integer widths).
fn card_div(fill_c: [u8; 3], border_c: [u8; 3], strong: bool) -> Div {
    let mut card = div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .w_full()
        .bg(col(fill_c))
        .border_color(col(border_c))
        .rounded(px(12.))
        .p(px(14.));
    card = if strong {
        card.border_2()
    } else {
        card.border_1()
    };
    card
}

/// A step heading ("Step 1 · …") in the body ink.
fn step_title(text: &str, rtl: bool) -> Div {
    div()
        .text_size(px(16.))
        .text_color(col(tone_ink()))
        .when(rtl, |this| this.text_right())
        .child(text.to_string())
}

/// One dropdown option row (selected rows get a bullet + medium weight).
fn option_row(
    id: impl Into<SharedString>,
    label: &str,
    selected: bool,
    rtl: bool,
) -> Stateful<Div> {
    let mut row = div()
        .id(id.into())
        .flex()
        .flex_row()
        .when(rtl, |this| this.flex_row_reverse().text_right())
        .items_center()
        .w_full()
        .px(px(10.))
        .py(px(7.))
        .rounded(px(8.))
        .cursor_pointer()
        .hover(|s| s.bg(col(tone_card_hover())))
        .child(if selected {
            format!("\u{2713} {label}")
        } else {
            format!("  {label}")
        });
    if selected {
        row = row
            .bg(col(tone_amber_tint()))
            .font_weight(FontWeight::MEDIUM);
    }
    row
}

/// A Spec 3 button: white card, sand border, amber on hover; the
/// primary (Transcribe) button is amber with white medium text while
/// enabled, and falls back to the plain disabled look when it is not
/// (matching the egui button's enabled/disabled fills).
fn button_div(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    enabled: bool,
    primary: bool,
) -> Stateful<Div> {
    let (bg_c, fg_c, border_c, hover_c) = match (primary, enabled) {
        (true, true) => (AMBER, WHITE, AMBER, AMBER_DARK),
        (true, false) => (tone_card(), tone_muted(), tone_border(), tone_card()),
        (false, true) => (tone_card(), tone_ink(), tone_border(), tone_card_hover()),
        (false, false) => (tone_card(), tone_muted(), tone_border(), tone_card()),
    };
    let mut button = div()
        .id(id.into())
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .px(px(16.))
        .py(px(9.))
        .rounded(px(10.))
        .border_1()
        .border_color(col(border_c))
        .bg(col(bg_c))
        .text_color(col(fg_c))
        .when(primary, |this| this.font_weight(FontWeight::MEDIUM))
        .child(label.into());
    if enabled {
        button = button.cursor_pointer().hover(move |s| s.bg(col(hover_c)));
    }
    button
}

/// Tiny tooltip view (gpui tooltips render an `AnyView`; the egui app
/// used `on_hover_text` for the disabled-reason and word-timestamp
/// hints, which this preserves).
struct TooltipView(SharedString);

impl Render for TooltipView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(px(8.))
            .py(px(4.))
            .rounded(px(6.))
            .bg(col(AMBER_DARK))
            .text_color(col(WHITE))
            .text_size(px(12.))
            .child(self.0.clone())
    }
}

fn with_hint(element: Stateful<Div>, hint: &'static str) -> Stateful<Div> {
    element.tooltip(move |_window, cx| {
        let hint = hint.to_string();
        cx.new(|_| TooltipView(hint.into())).into()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queue_add_dedupes_and_preserves_order() {
        // Spec 19: exact duplicates are ignored; FIFO order retained
        // (the worker drains front-first via `queue.remove(0)`).
        let mut q: Vec<PathBuf> = Vec::new();
        assert!(queue_add(&mut q, PathBuf::from("/m/a.mp3")));
        assert!(queue_add(&mut q, PathBuf::from("/m/b.mp3")));
        assert!(!queue_add(&mut q, PathBuf::from("/m/a.mp3")));
        assert_eq!(
            q,
            vec![PathBuf::from("/m/a.mp3"), PathBuf::from("/m/b.mp3")]
        );
        // Removal drops exactly the indexed item (queue row × button).
        q.remove(0);
        assert_eq!(q, vec![PathBuf::from("/m/b.mp3")]);
    }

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
        // Ready + no file selected -> ask to choose a file.
        let strings = &crate::i18n::EN;
        assert_eq!(
            disabled_reason_for(false, true, strings),
            "Choose a file in Step 1 first."
        );

        // Not ready -> point at the problem above (not "download").
        let reason = disabled_reason_for(false, false, strings);
        assert!(reason.contains("Fix the problem shown above"));
        assert!(!reason.to_lowercase().contains("download"));

        // Busy wins over everything.
        assert!(disabled_reason_for(true, true, strings).contains("wait"));
        assert!(disabled_reason_for(true, false, strings).contains("wait"));
    }

    #[test]
    fn model_cost_text_shows_download_size() {
        let nano = model_cost_text(ModelSize::Nano, &crate::i18n::EN);
        let full = model_cost_text(ModelSize::Full, &crate::i18n::EN);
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
            let ratio = contrast_ratio(WHITE, bg);
            assert!(ratio >= 4.5, "white on {bg:?}: contrast {ratio:.2} < 4.5");
        }
    }

    #[test]
    fn status_text_passes_aa_on_cream() {
        assert!(contrast_ratio(ERROR_TEXT, CREAM) >= 4.5);
        assert!(contrast_ratio(OK_TEXT, CREAM) >= 4.5);
    }

    #[test]
    fn dark_palette_passes_the_same_aa_gate() {
        // Spec 20: every text pairing used on dark surfaces.
        for (fg, bg, what) in [
            (DARK_INK, DARK_CREAM, "dark ink on dark cream"),
            (DARK_INK, DARK_CARD, "dark ink on dark card"),
            (DARK_MUTED, DARK_CREAM, "dark muted on dark cream"),
            (DARK_MUTED, DARK_CARD, "dark muted on dark card"),
            (DARK_ERROR_TEXT, DARK_CARD, "dark error on dark card"),
            (DARK_OK_TEXT, DARK_CARD, "dark ok on dark card"),
            (
                DARK_AMBER_DARK,
                DARK_CREAM,
                "dark amber-dark text on dark cream",
            ),
        ] {
            let ratio = contrast_ratio(fg, bg);
            assert!(ratio >= 4.5, "{what}: contrast {ratio:.2} < 4.5");
        }
        assert!(contrast_ratio(AMBER, DARK_CREAM) >= 3.0);
        assert!(contrast_ratio(AMBER, DARK_CARD) >= 3.0);
    }

    #[test]
    fn amber_accent_is_visible_against_cream() {
        // Accent used for large/important elements: WCAG non-text 3:1 floor.
        assert!(contrast_ratio(AMBER, CREAM) >= 3.0);
        assert!(contrast_ratio(AMBER, CARD) >= 3.0);
    }

    #[test]
    fn font_definitions_include_inter_and_noto_arabic() {
        // Spec 16: embedded faces registered in `main`, Inter leads
        // with Noto Sans Arabic as fallback.
        assert_eq!(FONT_FAMILY, "Inter");
        assert_eq!(FONT_FALLBACK_FAMILY, "Noto Sans Arabic");
        assert_eq!(FONT_FILES.len(), 7);
        for (i, bytes) in FONT_FILES.iter().enumerate() {
            assert!(!bytes.is_empty(), "embedded font {i} is empty");
        }
        let font = base_font();
        assert_eq!(&*font.family, FONT_FAMILY);
    }
}

// ---------------------------------------------------------------------------
// Headless gpui UI tests (Spec 12 bugfix batch): gpui ships a
// deterministic test platform — `#[gpui::test]` + `TestAppContext`
// render the real view into a headless window, run the real 50ms
// poll loop on a virtual clock, and drive the real worker thread
// (mock backend via env). This is the agent-friendly way to test
// the UI without a display: `cargo test` exercises typing-state,
// readiness, job start, and completion end to end. Pixel-level
// checks still use the Xvfb click-through (see GPUI.md).
// ---------------------------------------------------------------------------
#[cfg(test)]
mod gpui_ui_tests {
    use super::*;

    #[gpui::test]
    fn mock_transcription_completes_in_headless_window(cx: &mut gpui::TestAppContext) {
        // The view factory reads the mock env at construction.
        std::env::set_var("COHERE_TRANSCRIBE_MOCK", "1");
        std::env::set_var("COHERE_TRANSCRIBE_MOCK_TEXT", "hello gpui");

        let (view, cx) = cx.add_window_view(|_window, cx| {
            let input =
                cx.new(|cx| PathTextInput::new(crate::i18n::path_placeholder(UiLang::En), cx));
            TranscribeView::new(input, cx)
        });

        // Pump the virtual clock until the worker reports ready.
        for _ in 0..100 {
            if view.read_with(cx, |v, _| v.ready_ok()) {
                break;
            }
            cx.dispatcher.advance_clock(Duration::from_millis(60));
            cx.run_until_parked();
        }
        assert!(view.read_with(cx, |v, _| v.ready_ok()), "mock readiness");

        view.update(cx, |v, cx| {
            v.apply_path_text("/tmp/gpui-test.mp3".to_string(), cx);
        });
        assert!(
            view.read_with(cx, |v, _| v.selected_media().is_some()),
            "typed path is the source"
        );

        view.update(cx, |v, _cx| v.start_job());
        for _ in 0..300 {
            if view.read_with(cx, |v, _| v.completed.is_some()) {
                break;
            }
            cx.dispatcher.advance_clock(Duration::from_millis(60));
            cx.run_until_parked();
        }
        let text = view.read_with(cx, |v, _| {
            v.completed.as_ref().map(|c| c.transcript.text.clone())
        });
        assert_eq!(text.as_deref(), Some("hello gpui"));
        assert!(
            view.read_with(cx, |v, _| v.error.is_none()),
            "mock run must not error"
        );
    }
}
