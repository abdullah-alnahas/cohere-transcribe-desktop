# Plan 2 — Hardening, Multi-Platform, Extendability Seams

Spec: `codev/specs/2-hardening-extensions.md`
Baseline: Spec 1 shipped (8 commits, 34 tests, Linux x86_64 e2e proven).
Rule: every phase keeps `cargo test` green on Linux x86_64; env-gated real-binary and
fresh-cache download e2e re-run before the final phase commit.

## Phase 1: gui-correctness — wrong-file fixes + ffmpeg preflight + honest transcript pane

- Single source of truth for selected media: `path_text` only. Browse/drop set it; editing it is
  never shadowed by a stored `picked` path (remove `selected_media()` precedence bug).
- Completed job carries its source path (`CompletedJob { source_path, transcript }`); Save always
  targets the job's own source; existing `.txt` needs an explicit overwrite confirmation
  (in-UI confirm toggle) — never silently clobbered.
- Read-only, selectable transcript display + Copy button (no fake-editable cloned TextEdit).
- ffmpeg preflight: `check_ready()` on the preparer (locate binary, `--version` probe with timeout);
  readiness = transcriber + preparer; missing ffmpeg named in the error with cache path shown.
- Extract pure path/save decision logic into small testable helpers; unit tests for
  Browse→edit→transcribe-source and change-selection-before-save.
- AC: AC1, AC2, AC9 (partially — spinner/stick-bottom/banners/controls land with Phase 4 worker)

## Phase 2: process-download-hardening — lifecycle, transactional installs, pinned models

- `run_process`: bounded stderr ring (keep last N lines only), probe timeout on `--help`/`--version`,
  Unix process-group cancel (setpgid child, killpg, reap direct child; Windows fallback direct kill).
- Downloads: ureq timeouts, Content-Length progress logging (MB + % when known), streaming SHA-256
  for both zip and safetensors (no whole-file read), cancel honoured between reads.
- Transactional binary install: unpack to `cache/.staging-bin-<pid>`, verify `transcribe` exists and
  the `.complete` sentinel, swap into `bin/` (rename old aside, rename staging in, delete old);
  interrupted installs leave previous install intact. Repair path: UI download button also shown for
  corrupt-binary `BackendFailed`, not only `BackendNotFound`/`ModelMissing`.
- Model pinning: manifest with HF revision URLs (`resolve/<rev>/…`), exact expected size per file,
  SHA-256 for `model.safetensors` (verified streaming); size/hash mismatch → re-download that file.
- Tests: zip-slip entry rejected, SHA-mismatch zip rejected, corrupt model size detected,
  ffmpeg failure → typed error, download cancel removes partial file (local stub server or unit seams).
- AC: AC3 (process parts), AC4, AC5

## Phase 3: multiplatform — artifact table, paths, Windows readiness

- `(target_os, target_arch)` artifact table with upstream-published digests:
  linux-x86_64 `6b42ca38…`, linux-aarch64 `dddd5056…` (93,492,321 B),
  macos-aarch64 `bfdb772a…` (45,725,309 B). Unknown target → clear `DownloadFailed`/unsupported error.
- `EXE_SUFFIX` (`""` unix, `.exe` Windows) for binary and ffmpeg probing names.
- Platform cache dirs: `%LOCALAPPDATA%\cohere-transcribe-desktop` (Windows),
  `~/Library/Caches/cohere-transcribe-desktop` (macOS), XDG/COHERE_TRANSCRIBE_CACHE overrides first;
  no more CWD-relative `.cache` fallback (fall back to temp dir with a logged warning instead).
- Windows: `CREATE_NO_WINDOW` creation flag on child processes; `#![windows_subsystem = "windows"]`
  on the bin (cfg windows); rename-over-existing helper (remove dest file before rename on Windows).
- ETXTBSY retry matched per-OS (26 Unix, 32 Windows).
- Zip extraction: symlinks reconstructed on Unix via `unix_mode` file-type bits; metadata errors on
  other platforms ignored safely.
- Test suite compiles on Windows: stub-backend integration test `#[cfg(unix)]`, unit tests portable.
  (Cannot run Windows here — compile-gate by construction, labelled unverified in README/review.)
- AC: AC6

## Phase 4: seams — JobId worker, backend-owned readiness, manifest, word timestamps + SRT/VTT

- `JobId(u64)` stamped on `JobEvent`s and download events; events carry id so stale completions are
  ignorable.
- Persistent worker thread: owns preparer + transcriber built by a factory inside the worker
  (non-`Send` in-process models fit later); commands `Transcribe(JobSpec)`, `CheckReady(ModelId)`,
  `Cancel`, `Shutdown`. GUI readiness/banner state machine fed only by worker events — no
  GUI-thread probes, no `try_iter` wedge (disconnect → Idle + error).
- `check_ready` becomes backend-owned (`&self` only; store lives inside the backend).
  `MediaPreparer::check_ready` likewise. `Capabilities` read by the GUI
  (word-timestamp checkbox enabled only when supported; backend name shown).
- Model descriptor/manifest: `ModelId` (Stable) + `ModelDescriptor { id, hf_repo, revision, label,
  files: [(name, size, Option<sha256>)] }`; `ModelSize` becomes a thin compatibility alias or is
  replaced by `ModelId` throughout (prefer replace — internal API).
- Word timestamps: `JobSpec.word_timestamps`; CliTranscriber passes `--word-timestamps` and parses
  `start end word` lines (probed format) into `Word { speaker: None, .. }`;
  `Word.speaker: Option<String>` added now for diarization later. Mock stays honest
  (`capabilities.word_timestamps = false`, Unsupported), plus a mock that returns words for tests.
- Renderers: `render_srt`, `render_vtt` from words (fallback: whole-text single cue);
  GUI subtitle export buttons next to Save TXT.
- UI polish completing AC9: spinner while running/downloading, log stick-to-bottom,
  notice/error mutual exclusion, controls disabled while busy, Full-model download size in the button,
  picker error surfaced. `on_exit` cancels job + processes on window close.
- Cargo features: `gui` (default) gates `eframe`/`rfd` + `app`/`main`; `cargo build --no-default-features`
  builds the headless lib cleanly.
- AC: AC1 (worker parts), AC3 (lifecycle parts), AC7, AC8, AC9

## Phase 5: docs-tests-review — records, gates, SPIR review

- `cargo fmt` applied; fmt/clippy/test gates green; re-run env-gated real-binary test,
  fresh-cache download e2e (new pinning), and GUI launch smoke (mock + real cache).
- Correct Spec 1 records: review AC7 tick explained, "process-group-aware" claim, arch-critical
  "GUI thread never blocks", README "checksum-verified" wording → now true via Phase 2; note in
  Spec 2 review rather than rewriting history silently.
- README: platform matrix (what runs where, Windows blocked upstream), model sizes/pins, cache dirs
  per OS, Spec 2 architecture (worker, JobId, transactional installs).
- Write `codev/reviews/2-hardening-extensions.md` (AC1–AC10 evidence, deviations, metrics,
  debt, Spec 3 follow-ups); route facts to `arch-critical.md`/`lessons-critical.md` (HOT ≤10 facts)
  and refresh COLD `arch.md`/`lessons-learned.md`.
- AC: AC10

## Machine-readable phase list

```json
[
  {"phase": 1, "name": "gui-correctness", "status": "completed",
   "scope": ["path_text single source of truth", "CompletedJob source-bound save + confirm overwrite",
             "read-only transcript + Copy", "ffmpeg check_ready preflight + readiness aggregation",
             "path/save logic unit tests"],
   "acs": ["AC1", "AC2", "AC9"]},
  {"phase": 2, "name": "process-download-hardening", "status": "completed",
   "scope": ["bounded stderr ring", "probe timeouts", "unix process-group cancel",
             "download timeouts + Content-Length + streaming SHA-256",
             "transactional staging install + sentinel + UI repair for BackendFailed",
             "model revision+size+SHA pinning with re-download on mismatch",
             "tests: zip-slip, sha mismatch, corrupt model, ffmpeg failure"],
   "acs": ["AC3", "AC4", "AC5"]},
  {"phase": 3, "name": "multiplatform", "status": "completed",
   "scope": ["(os,arch) artifact table with published digests", "EXE_SUFFIX",
             "platform cache dirs (LOCALAPPDATA/Library Caches/XDG)", "CREATE_NO_WINDOW + windows_subsystem",
             "per-OS ETXTBSY", "zip symlink reconstruction", "cfg(unix) stub tests", "rename-over-existing"],
   "acs": ["AC6"]},
  {"phase": 4, "name": "seams", "status": "completed",
   "scope": ["JobId on events", "persistent worker + factory + command channel",
             "backend-owned check_ready", "ModelId + manifest descriptor",
             "word timestamps parse + Word.speaker", "SRT/VTT renderers + GUI export",
             "AC9 UI polish + on_exit cancel", "gui cargo feature for headless lib"],
   "acs": ["AC1", "AC3", "AC7", "AC8", "AC9"]},
  {"phase": 5, "name": "docs-tests-review", "status": "completed",
   "scope": ["cargo fmt/clippy/test green", "real-binary + fresh-cache e2e rerun", "GUI smoke",
             "Spec 1 record corrections", "README platform matrix", "Spec 2 review + HOT/COLD routing"],
   "acs": ["AC10"]}
]
```
