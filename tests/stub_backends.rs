//! Stub-executable tests for the CLI backend and ffmpeg preparer.
//! Fake `transcribe`/`ffmpeg` shell scripts record their argv and behave
//! (success / failure / empty / sleep) — no model weights needed (AC8).
//! Unix-only: stubs are `/bin/sh` scripts; on Windows this suite is skipped
//! wholesale so `cargo test` still compiles (Spec 2 AC6).
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use cohere_transcribe_desktop::cli::CliTranscriber;
use cohere_transcribe_desktop::domain::{
    CancelToken, JobEvent, Language, MediaPreparer, ModelSize, TranscribeError, TranscribeRequest,
    Transcriber, TranscriptMode,
};
use cohere_transcribe_desktop::ffmpeg::FfmpegMediaPreparer;
use cohere_transcribe_desktop::store::{model_spec, ModelStore};

fn write_executable(path: &Path, script: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, script).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn touch_model_files(store: &ModelStore, size: ModelSize) {
    // Sparse files at the pinned sizes: exact metadata, ~no disk/RAM.
    for spec in model_spec(size).files {
        let p = store.model_dir(size).join(spec.name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        let f = std::fs::File::create(&p).unwrap();
        f.set_len(spec.size).unwrap();
    }
}

/// Store in a temp cache whose `bin/transcribe` is a stub script.
/// Returns (tempdir guard, store, argv record file).
fn setup_stub(body: &str) -> (tempfile::TempDir, ModelStore, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let store = ModelStore::with_root(tmp.path().join("cache"));
    let argv_file = tmp.path().join("argv.txt");
    let script = format!(
        "#!/bin/sh\nprintf '%s\\n' \"$@\" >> '{}'\n{body}\n",
        argv_file.display()
    );
    write_executable(&store.binary_path(), &script);
    touch_model_files(&store, ModelSize::Nano);
    touch_model_files(&store, ModelSize::Full);
    (tmp, store, argv_file)
}

fn read_argv(path: &Path) -> Vec<String> {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .map(|s| s.to_string())
        .collect()
}

fn req(wav: PathBuf, model: ModelSize) -> TranscribeRequest {
    TranscribeRequest {
        media_path: PathBuf::from("video.mp4"),
        wav_path: wav,
        model,
        language: Language::Auto,
        mode: TranscriptMode::Verbatim,
        word_timestamps: false,
    }
}

#[test]
fn cli_success_records_args_and_returns_transcript() {
    let (_tmp, store, argv_file) =
        setup_stub("echo 'stub log line' >&2\necho 'stub transcript text'");
    let cli = CliTranscriber::new(store.clone());
    let mut events = Vec::new();
    let out = cli
        .transcribe(
            &req(PathBuf::from("/tmp/audio.wav"), ModelSize::Nano),
            &CancelToken::new(),
            &mut |e| events.push(e),
        )
        .unwrap();
    assert_eq!(out.text, "stub transcript text");
    assert_eq!(out.model_used, ModelSize::Nano);

    let argv = read_argv(&argv_file);
    assert!(argv.contains(&"-m".to_string()), "argv: {argv:?}");
    assert!(
        argv.contains(
            &store
                .model_dir(ModelSize::Nano)
                .to_string_lossy()
                .to_string()
        ),
        "nano dir in argv: {argv:?}"
    );
    assert!(argv.contains(&"--language".to_string()));
    assert!(argv.contains(&"auto".to_string()));
    assert!(argv.contains(&"--transcript-mode".to_string()));
    assert!(argv.contains(&"verbatim".to_string()));
    assert!(argv.contains(&"/tmp/audio.wav".to_string()));

    assert!(events.iter().any(|e| matches!(
        e,
        JobEvent::Log(l) if l.contains("stub log line")
    )));
    assert!(matches!(
        events.last().unwrap(),
        JobEvent::Stage(cohere_transcribe_desktop::domain::Stage::Done)
    ));
}

#[test]
fn cli_streams_stdout_lines_as_transcript_chunks() {
    // Spec 9: stdout text lines arrive as TranscriptChunk events during
    // the run, before the final authoritative parse.
    let (_tmp, store, _argv) = setup_stub("echo 'line one'\necho 'line two'");
    let cli = CliTranscriber::new(store.clone());
    let mut events = Vec::new();
    let out = cli
        .transcribe(
            &req(PathBuf::from("/tmp/audio.wav"), ModelSize::Nano),
            &CancelToken::new(),
            &mut |e| events.push(e),
        )
        .unwrap();
    assert_eq!(out.text, "line one\nline two");
    let chunks: Vec<String> = events
        .iter()
        .filter_map(|e| match e {
            JobEvent::TranscriptChunk(s) => Some(s.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        chunks,
        vec!["line one\n".to_string(), "line two\n".to_string()]
    );
}

#[test]
fn cli_chunks_exclude_word_timestamp_lines() {
    // With --word-timestamps the live preview must show transcript text
    // only — never the `start end word` lines the final parser consumes.
    let (_tmp, store, _argv) =
        setup_stub("echo 'Hello world.'\necho '0.00 0.50 Hello'\necho '0.50 1.00 world'");
    let cli = CliTranscriber::new(store.clone());
    let mut r = req(PathBuf::from("/tmp/audio.wav"), ModelSize::Nano);
    r.word_timestamps = true;
    let mut events = Vec::new();
    let out = cli
        .transcribe(&r, &CancelToken::new(), &mut |e| events.push(e))
        .unwrap();
    assert_eq!(out.words.as_ref().unwrap().len(), 2);
    let chunks: Vec<String> = events
        .iter()
        .filter_map(|e| match e {
            JobEvent::TranscriptChunk(s) => Some(s.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(chunks, vec!["Hello world.\n".to_string()]);
}

#[test]
fn run_process_forwards_both_streams_and_returns_stdout() {
    use cohere_transcribe_desktop::childproc::{run_process, OutputLine};
    let mut lines = Vec::new();
    let out = run_process(
        Path::new("/bin/sh"),
        &[
            std::ffi::OsString::from("-c"),
            std::ffi::OsString::from("echo out1; echo err1 >&2; echo out2"),
        ],
        &CancelToken::new(),
        &mut |l| lines.push(l),
    )
    .unwrap();
    assert_eq!(out.exit_code, Some(0));
    assert_eq!(out.stdout, "out1\nout2\n");
    assert!(lines.contains(&OutputLine::Stdout("out1".to_string())));
    assert!(lines.contains(&OutputLine::Stdout("out2".to_string())));
    assert!(lines.contains(&OutputLine::Stderr("err1".to_string())));
}

#[test]
fn cli_full_model_uses_full_dir() {
    let (_tmp, store, argv_file) = setup_stub("echo 'full text'");
    let cli = CliTranscriber::new(store.clone());
    let out = cli
        .transcribe(
            &req(PathBuf::from("/tmp/a.wav"), ModelSize::Full),
            &CancelToken::new(),
            &mut |_| {},
        )
        .unwrap();
    assert_eq!(out.text, "full text");
    assert_eq!(out.model_used, ModelSize::Full);
    let argv = read_argv(&argv_file);
    assert!(
        argv.contains(
            &store
                .model_dir(ModelSize::Full)
                .to_string_lossy()
                .to_string()
        ),
        "argv: {argv:?}"
    );
    // Nano dir must NOT be passed when Full was requested.
    assert!(
        !argv.contains(
            &store
                .model_dir(ModelSize::Nano)
                .to_string_lossy()
                .to_string()
        ),
        "nano dir must not appear for Full request: {argv:?}"
    );
}

#[test]
fn cli_nonzero_exit_maps_to_backend_failed_with_stderr() {
    let (_tmp, store, _argv) = setup_stub("echo 'fatal stub error' >&2\nexit 3");
    let cli = CliTranscriber::new(store);
    let err = cli
        .transcribe(
            &req(PathBuf::from("/tmp/a.wav"), ModelSize::Nano),
            &CancelToken::new(),
            &mut |_| {},
        )
        .unwrap_err();
    match err {
        TranscribeError::BackendFailed { exit, stderr_tail } => {
            assert_eq!(exit, Some(3));
            assert!(
                stderr_tail.contains("fatal stub error"),
                "tail: {stderr_tail}"
            );
        }
        other => panic!("expected BackendFailed, got {other:?}"),
    }
}

#[test]
fn cli_empty_stdout_is_invalid_output() {
    let (_tmp, store, _argv) = setup_stub("exit 0");
    let cli = CliTranscriber::new(store);
    let err = cli
        .transcribe(
            &req(PathBuf::from("/tmp/a.wav"), ModelSize::Nano),
            &CancelToken::new(),
            &mut |_| {},
        )
        .unwrap_err();
    // The message must tell the user what likely happened (no speech in
    // the file), not just that the backend produced nothing.
    assert!(
        matches!(err, TranscribeError::InvalidOutput(ref m) if m.contains("no speech detected")),
        "got {err:?}"
    );
}

#[test]
fn cli_cancel_kills_sleeping_stub_promptly() {
    let (_tmp, store, _argv) = setup_stub("exec sleep 30");
    let cli = CliTranscriber::new(store);
    let token = CancelToken::new();
    let token2 = token.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let result = cli.transcribe(
            &req(PathBuf::from("/tmp/a.wav"), ModelSize::Nano),
            &token2,
            &mut |_| {},
        );
        let _ = tx.send(result.map(|_| ()));
    });
    std::thread::sleep(Duration::from_millis(300));
    let started = Instant::now();
    token.cancel();
    let result = rx
        .recv_timeout(Duration::from_secs(10))
        .expect("transcribe must return after cancel");
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "cancel took {:?}",
        started.elapsed()
    );
    assert!(
        matches!(result, Err(TranscribeError::Cancelled)),
        "got {result:?}"
    );
}

#[test]
fn cli_word_timestamps_flag_and_output_parsing() {
    // Spec 2 AC8 supersedes the Spec 1 "unsupported" behaviour: the CLI
    // is asked for timestamps and the `start end word` lines are parsed.
    let (_tmp, store, argv_file) =
        setup_stub("printf 'hi there\\n0.00 0.50 hi\\n0.50 1.25 there\\n'");
    let cli = CliTranscriber::new(store);
    let mut r = req(PathBuf::from("/tmp/a.wav"), ModelSize::Nano);
    r.word_timestamps = true;
    let out = cli
        .transcribe(&r, &CancelToken::new(), &mut |_| {})
        .unwrap();
    assert_eq!(out.text, "hi there");
    let words = out.words.as_ref().unwrap();
    assert_eq!(words.len(), 2);
    assert_eq!(words[1].text, "there");
    assert!(words.iter().all(|w| w.speaker.is_none()));
    let argv = read_argv(&argv_file);
    assert!(
        argv.contains(&"--word-timestamps".to_string()),
        "flag in argv: {argv:?}"
    );
}

#[test]
fn check_ready_missing_model_fails_before_probe() {
    let tmp = tempfile::tempdir().unwrap();
    let store = ModelStore::with_root(tmp.path().join("cache"));
    write_executable(&store.binary_path(), "#!/bin/sh\necho ok\n");
    // No model files at all.
    let cli = CliTranscriber::new(store.clone());
    let err = cli.check_ready(ModelSize::Nano).unwrap_err();
    assert!(
        matches!(err, TranscribeError::ModelMissing { .. }),
        "got {err:?}"
    );
}

#[test]
fn ffmpeg_preparer_builds_expected_argv_and_creates_wav() {
    let tmp = tempfile::tempdir().unwrap();
    let argv_file = tmp.path().join("ffmpeg-argv.txt");
    let stub = tmp.path().join("fake-ffmpeg");
    let script = format!(
        "#!/bin/sh\nprintf '%s\\n' \"$@\" >> '{}'\nfor last; do :; done\nprintf 'wav-bytes' > \"$last\"\n",
        argv_file.display()
    );
    write_executable(&stub, &script);
    let prep = FfmpegMediaPreparer::new(stub);
    let dst = tmp.path().join("audio.wav");
    prep.prepare(
        Path::new("movie.mkv"),
        &dst,
        &CancelToken::new(),
        &mut |_| {},
    )
    .unwrap();
    assert_eq!(std::fs::read(&dst).unwrap(), b"wav-bytes");
    let argv = read_argv(&argv_file);
    for expected in [
        "-i",
        "movie.mkv",
        "-vn",
        "-ac",
        "1",
        "-ar",
        "16000",
        "-f",
        "wav",
    ] {
        assert!(
            argv.contains(&expected.to_string()),
            "missing {expected} in {argv:?}"
        );
    }
    assert_eq!(argv.last().unwrap(), &dst.to_string_lossy().to_string());
}

#[test]
fn ffmpeg_preparer_requests_info_loglevel_and_forwards_duration() {
    // Regression (Bugfix 2026-12-10, click-through): with `-loglevel
    // warning` ffmpeg suppresses its info-level `Duration:` header, so
    // the GUI never learned the media length and the Spec 11 remaining-
    // time estimate never appeared in real runs. The preparer must ask
    // for "info" and forward the Duration line as a Log event.
    let tmp = tempfile::tempdir().unwrap();
    let argv_file = tmp.path().join("ffmpeg-argv.txt");
    let stub = tmp.path().join("fake-ffmpeg");
    let script = format!(
        "#!/bin/sh\nprintf '%s\\n' \"$@\" >> '{}'\necho '  Duration: 00:00:30.02, start: 0.000000, bitrate: 64 kb/s' >&2\nfor last; do :; done\nprintf 'wav-bytes' > \"$last\"\n",
        argv_file.display()
    );
    write_executable(&stub, &script);
    let prep = FfmpegMediaPreparer::new(stub);
    let dst = tmp.path().join("audio.wav");
    let events = std::sync::Arc::new(std::sync::Mutex::new(Vec::<JobEvent>::new()));
    let events_sink = events.clone();
    prep.prepare(
        Path::new("movie.mkv"),
        &dst,
        &CancelToken::new(),
        &mut move |ev| events_sink.lock().unwrap().push(ev),
    )
    .unwrap();
    let argv = read_argv(&argv_file);
    let level_at = argv
        .iter()
        .position(|a| a == "-loglevel")
        .expect("-loglevel missing from ffmpeg argv");
    assert_eq!(
        argv.get(level_at + 1).map(String::as_str),
        Some("info"),
        "argv: {argv:?}"
    );
    let events = events.lock().unwrap();
    let saw_duration = events
        .iter()
        .any(|ev| matches!(ev, JobEvent::Log(line) if line.contains("Duration: 00:00:30.02")));
    assert!(saw_duration, "events: {events:?}");
}

#[test]
fn ffmpeg_failure_maps_to_backend_failed_with_stderr() {
    let tmp = tempfile::tempdir().unwrap();
    let stub = tmp.path().join("fake-ffmpeg");
    write_executable(&stub, "#!/bin/sh\necho 'moov atom not found' >&2\nexit 3\n");
    let prep = FfmpegMediaPreparer::new(stub);
    let dst = tmp.path().join("audio.wav");
    let err = prep
        .prepare(
            Path::new("broken.mkv"),
            &dst,
            &CancelToken::new(),
            &mut |_| {},
        )
        .unwrap_err();
    match err {
        TranscribeError::BackendFailed { exit, stderr_tail } => {
            assert_eq!(exit, Some(3));
            // Actionable prefix (so the user knows it's ffmpeg/the file) AND
            // the raw ffmpeg diagnostic must both be present.
            assert!(
                stderr_tail.contains("ffmpeg could not read the media file"),
                "missing actionable prefix: {stderr_tail:?}"
            );
            assert!(
                stderr_tail.contains("moov atom not found"),
                "missing ffmpeg stderr: {stderr_tail:?}"
            );
        }
        other => panic!("expected BackendFailed, got {other:?}"),
    }
    assert!(
        !dst.exists(),
        "failed ffmpeg must not leave a fake wav behind"
    );
}

#[test]
fn ffmpeg_zero_exit_but_no_output_is_invalid() {
    // ffmpeg can exit 0 without producing the requested wav (e.g. no audio
    // stream / bad filter). We must not report success or leave a ghost file.
    let tmp = tempfile::tempdir().unwrap();
    let stub = tmp.path().join("fake-ffmpeg");
    write_executable(&stub, "#!/bin/sh\nexit 0\n");
    let prep = FfmpegMediaPreparer::new(stub);
    let dst = tmp.path().join("audio.wav");
    let err = prep
        .prepare(
            Path::new("silent.mp4"),
            &dst,
            &CancelToken::new(),
            &mut |_| {},
        )
        .unwrap_err();
    assert!(
        matches!(err, TranscribeError::InvalidOutput(ref m) if m.contains("produced no audio")),
        "got {err:?}"
    );
    assert!(!dst.exists());
}

#[test]
fn ffmpeg_empty_output_is_invalid() {
    let tmp = tempfile::tempdir().unwrap();
    let stub = tmp.path().join("fake-ffmpeg");
    // Creates an empty file then exits 0.
    write_executable(
        &stub,
        "#!/bin/sh\nfor last; do :; done\n: > \"$last\"\nexit 0\n",
    );
    let prep = FfmpegMediaPreparer::new(stub);
    let dst = tmp.path().join("audio.wav");
    let err = prep
        .prepare(
            Path::new("silent.mp4"),
            &dst,
            &CancelToken::new(),
            &mut |_| {},
        )
        .unwrap_err();
    assert!(
        matches!(err, TranscribeError::InvalidOutput(_)),
        "got {err:?}"
    );
}

#[test]
fn ffmpeg_prepare_honours_precancel() {
    let tmp = tempfile::tempdir().unwrap();
    let stub = tmp.path().join("fake-ffmpeg");
    write_executable(&stub, "#!/bin/sh\nsleep 30\n");
    let prep = FfmpegMediaPreparer::new(stub);
    let dst = tmp.path().join("audio.wav");
    let cancel = CancelToken::new();
    cancel.cancel();
    let err = prep
        .prepare(Path::new("in.mp4"), &dst, &cancel, &mut |_| {})
        .unwrap_err();
    assert!(matches!(err, TranscribeError::Cancelled), "got {err:?}");
}

#[test]
fn ffmpeg_check_ready_uses_single_dash_version_flag() {
    // Regression: ffmpeg 8.x prints its banner for `--version` but exits 8;
    // `-version` is the documented flag and exits 0. The probe must use it.
    let tmp = tempfile::tempdir().unwrap();
    let fake = tmp.path().join("fake-ffmpeg");
    write_executable(
        &fake,
        "#!/bin/sh\nif [ \"$1\" = \"-version\" ]; then exit 0; fi\nexit 8\n",
    );
    let prep = FfmpegMediaPreparer::new(fake);
    prep.check_ready()
        .expect("ffmpeg that answers -version must be considered working");
}

#[test]
fn ffmpeg_check_ready_distinguishes_missing_and_broken() {
    let tmp = tempfile::tempdir().unwrap();
    let missing = tmp.path().join("no-such-ffmpeg");
    let prep = FfmpegMediaPreparer::new(missing.clone());
    let err = prep.check_ready().unwrap_err();
    assert!(
        matches!(err, TranscribeError::BackendNotFound { ref path } if path == &missing),
        "got {err:?}"
    );

    let broken = tmp.path().join("fake-ffmpeg");
    write_executable(&broken, "#!/bin/sh\nexit 1\n");
    let prep = FfmpegMediaPreparer::new(broken);
    let err = prep.check_ready().unwrap_err();
    // Bugfix: a broken ffmpeg is ToolBroken, not BackendFailed, so the GUI
    // does not offer a download that cannot repair it.
    assert!(
        matches!(err, TranscribeError::ToolBroken { ref tool, .. } if tool == "ffmpeg"),
        "got {err:?}"
    );
}
