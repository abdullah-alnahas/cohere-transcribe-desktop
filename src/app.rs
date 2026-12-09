//! egui application (Phase 3): a thin view over the job runner.
//! All behaviour lives in `store`/`runner`/`render`; this module only
//! collects inputs, spawns one worker thread per job, and renders events.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::Duration;

use eframe::egui;

use cohere_transcribe_desktop::cli::CliTranscriber;
use cohere_transcribe_desktop::download::{run_download, DownloadEvent};
use cohere_transcribe_desktop::domain::{
    CancelToken, JobEvent, Language, MediaPreparer, ModelSize, Stage, TranscribeError,
    Transcript, TranscriptMode, Transcriber,
};
use cohere_transcribe_desktop::ffmpeg::FfmpegMediaPreparer;
use cohere_transcribe_desktop::mock::{FakeMediaPreparer, MockTranscriber};
use cohere_transcribe_desktop::render::render_txt;
use cohere_transcribe_desktop::runner::{JobRunner, JobSpec};
use cohere_transcribe_desktop::store::ModelStore;

const MEDIA_EXTENSIONS: [&str; 13] = [
    "mp4", "mkv", "webm", "mov", "avi", "m4v", "mp3", "wav", "flac", "ogg", "m4a", "aac", "opus",
];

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
    runner: JobRunner,
    mock_mode: bool,

    /// Single source of truth for the media to transcribe. Browse and
    /// drag-and-drop write into it; user edits always win (Spec 2 AC1).
    path_text: String,
    model: ModelSize,
    /// `"auto"` or a language code.
    lang_code: String,
    mode: TranscriptMode,

    state: RunState,
    rx: Option<Receiver<JobEvent>>,
    dl_rx: Option<Receiver<DownloadEvent>>,
    dl_cancel: Option<CancelToken>,
    logs: Vec<String>,
    completed: Option<CompletedJob>,
    /// Source of the job currently running; becomes `CompletedJob.source`.
    pending_source: Option<PathBuf>,
    /// Second click on Save confirms overwriting an existing output file.
    confirm_overwrite: bool,
    notice: Option<String>,
    error: Option<String>,

    ready: Result<(), TranscribeError>,
}

impl App {
    pub fn new() -> Self {
        let store = ModelStore::new();
        let mock_mode = std::env::var("COHERE_TRANSCRIBE_MOCK").is_ok_and(|v| v == "1");
        let runner = if mock_mode {
            let preparer: Arc<dyn MediaPreparer> = Arc::new(FakeMediaPreparer);
            let transcriber: Arc<dyn Transcriber> = Arc::new(MockTranscriber::default());
            JobRunner::new(preparer, transcriber)
        } else {
            let preparer: Arc<dyn MediaPreparer> =
                Arc::new(FfmpegMediaPreparer::from_store(&store));
            let transcriber: Arc<dyn Transcriber> =
                Arc::new(CliTranscriber::new(store.clone()));
            JobRunner::new(preparer, transcriber)
        };
        let mut app = Self {
            store,
            runner,
            mock_mode,
            path_text: String::new(),
            model: ModelSize::default(),
            lang_code: "auto".to_string(),
            mode: TranscriptMode::default(),
            state: RunState::Idle,
            rx: None,
            dl_rx: None,
            dl_cancel: None,
            logs: Vec::new(),
            completed: None,
            pending_source: None,
            confirm_overwrite: false,
            notice: None,
            error: None,
            ready: Ok(()),
        };
        app.refresh_ready();
        app
    }

    fn refresh_ready(&mut self) {
        if self.mock_mode {
            self.ready = Ok(());
            return;
        }
        self.ready = self.runner.check_ready(self.model, &self.store);
    }

    fn selected_media(&self) -> Option<PathBuf> {
        effective_source(&self.path_text)
    }

    fn is_running(&self) -> bool {
        matches!(self.state, RunState::Running { .. })
    }

    fn start_job(&mut self) {
        let Some(media) = self.selected_media() else {
            self.error = Some("Choose a video or audio file first.".to_string());
            return;
        };
        if self.ready.is_err() {
            self.refresh_ready();
            if self.ready.is_err() {
                return;
            }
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
        };
        let (tx, rx) = channel();
        let cancel = CancelToken::new();
        let runner = self.runner.clone();
        let worker_cancel = cancel.clone();
        std::thread::spawn(move || {
            runner.run(&spec, &worker_cancel, &tx);
        });
        self.state = RunState::Running {
            cancel,
            stage: Some(Stage::ExtractingAudio),
        };
        self.rx = Some(rx);
        self.logs.clear();
        self.completed = None;
        self.confirm_overwrite = false;
        self.notice = None;
        self.error = None;
    }

    fn cancel_job(&mut self) {
        if let RunState::Running { cancel, .. } = &self.state {
            cancel.cancel();
        }
    }

    fn is_downloading(&self) -> bool {
        self.dl_rx.is_some()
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

    fn drain_events(&mut self) {
        let events: Vec<JobEvent> = match &self.rx {
            Some(rx) => rx.try_iter().collect(),
            None => return,
        };
        let mut finished = false;
        for event in events {
            match event {
                JobEvent::Stage(stage) => {
                    if let RunState::Running { stage: s, .. } = &mut self.state {
                        *s = Some(stage);
                    }
                }
                JobEvent::Log(line) => {
                    self.logs.push(line);
                    if self.logs.len() > 500 {
                        let overflow = self.logs.len() - 500;
                        self.logs.drain(0..overflow);
                    }
                }
                JobEvent::Completed(Ok(transcript)) => {
                    if let Some(source) = self.pending_source.take() {
                        self.completed = Some(CompletedJob { source, transcript });
                    }
                    self.confirm_overwrite = false;
                    finished = true;
                }
                JobEvent::Completed(Err(TranscribeError::Cancelled)) => {
                    self.notice = Some("Cancelled.".to_string());
                    finished = true;
                }
                JobEvent::Completed(Err(e)) => {
                    self.error = Some(e.to_string());
                    finished = true;
                }
            }
        }
        if finished {
            self.state = RunState::Idle;
            self.rx = None;
        }
    }

    /// Save the completed job's transcript next to *its own* source file.
    /// If the target exists, the first click arms `confirm_overwrite` and
    /// asks; only a second, confirmed click writes.
    fn save_transcript(&mut self) {
        let Some(done) = &self.completed else { return };
        let target = dest_for(&done.source, "txt");
        match save_decision(&target, self.confirm_overwrite) {
            SaveDecision::NeedsConfirm => {
                self.confirm_overwrite = true;
                self.notice = Some(format!(
                    "{} already exists — click Save again to overwrite it.",
                    target.display()
                ));
                self.error = None;
            }
            SaveDecision::Write => {
                let body = render_txt(&done.transcript);
                match std::fs::write(&target, body) {
                    Ok(()) => {
                        self.confirm_overwrite = false;
                        self.notice =
                            Some(format!("Saved transcript to {}", target.display()));
                        self.error = None;
                    }
                    Err(e) => {
                        self.error =
                            Some(format!("Could not save {}: {e}", target.display()));
                    }
                }
            }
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


impl eframe::App for App {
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

        self.drain_events();
        self.drain_downloads();
        if self.is_running() || self.is_downloading() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Cohere Transcribe — video to text (local)");
            if self.mock_mode {
                ui.label("⚠ Mock mode (COHERE_TRANSCRIBE_MOCK=1): no real transcription.");
            }
            ui.add_space(6.0);

            // --- File row ---
            ui.horizontal(|ui| {
                if ui.button("Browse…").clicked() {
                    let picked = rfd::FileDialog::new()
                        .add_filter("Media files", &MEDIA_EXTENSIONS)
                        .pick_file();
                    match picked {
                        Some(p) => {
                            self.path_text = p.to_string_lossy().to_string();
                            self.notice = None;
                        }
                        None => {
                            self.notice = Some("No file chosen.".to_string());
                        }
                    }
                }
                ui.label("File (or drop it onto this window):");
            });
            ui.add(
                egui::TextEdit::singleline(&mut self.path_text)
                    .desired_width(f32::INFINITY)
                    .hint_text("/path/to/video.mp4"),
            );
            ui.add_space(6.0);

            // --- Options row ---
            ui.horizontal(|ui| {
                egui::ComboBox::from_label("Model")
                    .selected_text(self.model.label())
                    .show_ui(ui, |ui| {
                        let changed = ui
                            .selectable_value(
                                &mut self.model,
                                ModelSize::Nano,
                                ModelSize::Nano.label(),
                            )
                            .changed()
                            || ui
                                .selectable_value(
                                    &mut self.model,
                                    ModelSize::Full,
                                    ModelSize::Full.label(),
                                )
                                .changed();
                        if changed {
                            self.refresh_ready();
                        }
                    });

                egui::ComboBox::from_label("Language")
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
                            ui.selectable_value(&mut self.lang_code, code.to_string(), code);
                        }
                    });

                egui::ComboBox::from_label("Mode")
                    .selected_text(match self.mode {
                        TranscriptMode::Verbatim => "Verbatim",
                        TranscriptMode::Clean => "Clean",
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.mode,
                            TranscriptMode::Verbatim,
                            "Verbatim",
                        );
                        ui.selectable_value(&mut self.mode, TranscriptMode::Clean, "Clean");
                    });
            });

            // --- Readiness / errors ---
            if let Err(e) = &self.ready {
                ui.add_space(4.0);
                ui.colored_label(
                    egui::Color32::RED,
                    format!(
                        "Not ready: {e}. Cache: {}",
                        self.store.cache_root().display()
                    ),
                );
                // Repair is also offered for a corrupt installed
                // binary that fails its probe (Spec 2 AC4): ensure_binary
                // reinstalls transactionally when the probe fails.
                let downloadable = matches!(
                    e,
                    TranscribeError::BackendNotFound { .. }
                        | TranscribeError::ModelMissing { .. }
                        | TranscribeError::BackendFailed { .. }
                );
                if downloadable && !self.mock_mode {
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(
                                !self.is_downloading() && !self.is_running(),
                                egui::Button::new(format!(
                                    "⬇ Download missing pieces ({} model)",
                                    self.model.dir_name()
                                )),
                            )
                            .clicked()
                        {
                            self.start_download();
                        }
                        if self.is_downloading()
                            && ui.button("■ Cancel download").clicked()
                        {
                            if let Some(c) = &self.dl_cancel {
                                c.cancel();
                            }
                        }
                    });
                }
            }
            if let Some(err) = &self.error {
                ui.colored_label(egui::Color32::RED, err);
            }
            if let Some(note) = &self.notice {
                ui.colored_label(egui::Color32::GREEN, note);
            }

            ui.add_space(6.0);

            // --- Action row ---
            ui.horizontal(|ui| {
                let can_start = !self.is_running()
                    && self.ready.is_ok()
                    && self.selected_media().is_some();
                if ui
                    .add_enabled(can_start, egui::Button::new("▶ Transcribe"))
                    .clicked()
                {
                    self.start_job();
                }
                if ui
                    .add_enabled(self.is_running(), egui::Button::new("■ Cancel"))
                    .clicked()
                {
                    self.cancel_job();
                }
                let can_save = !self.is_running() && self.completed.is_some();
                let save_label = if self.confirm_overwrite {
                    "💾 Click again to overwrite"
                } else {
                    "💾 Save .txt"
                };
                if ui
                    .add_enabled(can_save, egui::Button::new(save_label))
                    .clicked()
                {
                    self.save_transcript();
                }
                if let RunState::Running { stage, .. } = &self.state {
                    ui.label(stage.as_ref().map(stage_label).unwrap_or_default());
                }
            });

            ui.add_space(6.0);

            // --- Transcript ---
            ui.horizontal(|ui| {
                ui.label("Transcript:");
                if self.completed.is_some()
                    && ui.button("Copy").clicked()
                {
                    let text = self
                        .completed
                        .as_ref()
                        .map(|c| c.transcript.text.clone())
                        .unwrap_or_default();
                    ui.ctx().copy_text(text);
                    self.notice = Some("Transcript copied to clipboard.".to_string());
                    self.error = None;
                }
            });
            egui::ScrollArea::vertical()
                .id_salt("transcript")
                .max_height(220.0)
                .show(ui, |ui| {
                    match &self.completed {
                        Some(done) => {
                            // Honestly read-only: selectable text, no fake editor.
                            ui.add(
                                egui::Label::new(&done.transcript.text).selectable(true),
                            );
                        }
                        None => {
                            ui.label("(nothing transcribed yet)");
                        }
                    }
                });

            ui.add_space(4.0);

            // --- Log ---
            ui.label("Log:");
            egui::ScrollArea::vertical()
                .id_salt("log")
                .max_height(140.0)
                .show(ui, |ui| {
                    for line in &self.logs {
                        ui.label(line);
                    }
                });
        });
    }
}

fn stage_label(stage: &Stage) -> String {
    match stage {
        Stage::ExtractingAudio => "Extracting audio (ffmpeg)…".to_string(),
        Stage::LoadingModel(model) => format!("Loading model ({})…", model.dir_name()),
        Stage::Transcribing => "Transcribing…".to_string(),
        Stage::Done => "Done".to_string(),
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
        assert_eq!(effective_source("  /a/b.mkv "), Some(PathBuf::from("/a/b.mkv")));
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
}
