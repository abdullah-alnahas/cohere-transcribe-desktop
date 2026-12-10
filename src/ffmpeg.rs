//! `FfmpegMediaPreparer`: video/audio file -> 16 kHz mono WAV via ffmpeg.
//! This is the *only* component that knows about media containers; every
//! transcription backend downstream receives the same prepared WAV.

use std::path::{Path, PathBuf};

use crate::childproc::run_process;
use crate::domain::{CancelToken, JobEvent, MediaPreparer, ProgressSink, Stage, TranscribeError};
use crate::store::ModelStore;

#[derive(Clone, Debug)]
pub struct FfmpegMediaPreparer {
    ffmpeg: PathBuf,
}

impl FfmpegMediaPreparer {
    pub fn new(ffmpeg: PathBuf) -> Self {
        Self { ffmpeg }
    }

    pub fn from_store(store: &ModelStore) -> Self {
        Self::new(store.ffmpeg_path())
    }
}

/// Resolve `name` against PATH (used when the configured ffmpeg path is a
/// bare program name like `ffmpeg` rather than a filesystem path).
pub fn find_in_path(name: &Path) -> Option<PathBuf> {
    if name.components().count() > 1 || name.is_absolute() {
        return name.is_file().then(|| name.to_path_buf());
    }
    let paths = std::env::var_os("PATH")?;
    std::env::split_paths(&paths)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

impl MediaPreparer for FfmpegMediaPreparer {
    fn check_ready(&self) -> Result<(), TranscribeError> {
        let resolved =
            find_in_path(&self.ffmpeg).ok_or_else(|| TranscribeError::BackendNotFound {
                path: self.ffmpeg.clone(),
            })?;
        // `-version` (single dash) is ffmpeg's documented option. `--version`
        // prints the banner but then fails with exit 8 on ffmpeg 8.x, which
        // used to disable transcription even though ffmpeg works.
        // 15s, not 5s: a cold or loaded machine can take a while to page in
        // ffmpeg, and a false negative here wrongly disables transcription.
        if crate::childproc::probe_ok(
            &resolved,
            &[std::ffi::OsString::from("-version")],
            std::time::Duration::from_secs(15),
        ) {
            Ok(())
        } else {
            Err(TranscribeError::ToolBroken {
                tool: "ffmpeg".to_string(),
                reason: format!(
                    "{} did not answer `-version` (set FFMPEG_BIN to a working ffmpeg)",
                    resolved.display()
                ),
            })
        }
    }

    fn prepare(
        &self,
        src: &Path,
        dst_wav: &Path,
        cancel: &CancelToken,
        emit: ProgressSink<'_>,
    ) -> Result<(), TranscribeError> {
        emit(JobEvent::Stage(Stage::ExtractingAudio));
        if cancel.is_cancelled() {
            return Err(TranscribeError::Cancelled);
        }
        if let Some(parent) = dst_wav.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let args: Vec<std::ffi::OsString> = vec![
            "-y".into(),
            "-hide_banner".into(),
            "-loglevel".into(),
            // "info", not "warning": the Spec 11 remaining-time estimate
            // is derived from ffmpeg's info-level `Duration:` header
            // line, which "warning" would suppress (Bugfix 2026-12-10:
            // ETA never appeared in real runs). The extra info-level
            // lines are fine — the GUI log ring caps stored lines.
            "info".into(),
            "-i".into(),
            src.as_os_str().to_os_string(),
            "-vn".into(),
            "-ac".into(),
            "1".into(),
            "-ar".into(),
            "16000".into(),
            "-f".into(),
            "wav".into(),
            dst_wav.as_os_str().to_os_string(),
        ];
        let out = run_process(&self.ffmpeg, &args, cancel, &mut |line| {
            use crate::childproc::OutputLine;
            if let OutputLine::Stderr(line) = line {
                emit(JobEvent::Log(line));
            }
            // ffmpeg stdout carries no transcript text; ignore it.
        })?;
        if let Err(e) = out.ensure_success() {
            // Name the tool that actually failed and suggest a fix:
            // "backend failed" alone leaves the user guessing.
            return match e {
                TranscribeError::BackendFailed { exit, stderr_tail } => {
                    let stderr_tail = format!(
                        "ffmpeg could not read the media file \
                         (is it a supported video or audio file?)\n{stderr_tail}"
                    );
                    Err(TranscribeError::BackendFailed { exit, stderr_tail })
                }
                other => Err(other),
            };
        }
        if !dst_wav.is_file()
            || std::fs::metadata(dst_wav)
                .map(|m| m.len() == 0)
                .unwrap_or(true)
        {
            return Err(TranscribeError::InvalidOutput(format!(
                "ffmpeg produced no audio at {}",
                dst_wav.display()
            )));
        }
        Ok(())
    }
}
