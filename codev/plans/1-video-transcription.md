# Plan: Video Transcription Desktop App (v1)

## Metadata
- **ID**: plan-2026-12-10-video-transcription
- **Status**: approved (user approved Option 1 on 2026-12-10; spec consultation logged in spec)
- **Specification**: [../specs/1-video-transcription.md](../specs/1-video-transcription.md)
- **Created**: 2026-12-10

## Executive Summary
Build the smallest Rust desktop app that satisfies Spec 1, on the consultation-chosen seam: egui GUI → job runner (one sync worker thread, mpsc events, `CancelToken`) → media preparer (ffmpeg → 16 kHz mono WAV in a per-job temp dir) → `Transcriber` trait with `CliTranscriber` (pinned prebuilt `transcribe` binary) and `MockTranscriber`. A `ModelStore` owns all paths (binary resolution, Nano/Full model dirs side by side in the cache) and the preflight checks. No libtorch, no Python, no tokio, no shell spawn anywhere. Future backends (transcribe-server, in-process libtorch) and formats (SRT/VTT) attach behind the same traits without GUI changes.

Decisions pinned here (spec left them open):
- **GUI**: `eframe`/`egui` (pure-Rust wgpu/gl chain; builds on this machine where GTK/WebKit dev libs are absent — Tauri/gtk rejected for exactly that reason).
- **File dialog**: `rfd` with the `xdg-portal` feature (no GTK compile dependency); drag-and-drop path entry as fallback (eframe dropped-file events). Verify it compiles + opens here in Phase 3; if the portal path fails on this desktop, fall back to a typed path field — never add a GTK build dep silently.
- **Cache layout**: `$XDG_CACHE_HOME/cohere-transcribe-desktop/` or `~/.cache/cohere-transcribe-desktop/`, containing `bin/` (transcribe zip contents), `models/nano/`, `models/full/`. Overrides: `TRANSCRIBE_BIN` (binary path) > beside-exe > cache `bin/transcribe`. `COHERE_TRANSCRIBE_CACHE` overrides the cache root.
- **Downloads (Phase 4)**: blocking `ureq` on the worker thread; HF `resolve/main/<file>` URLs for the 4 model files per size; GitHub release zip for the pinned `transcribe` release, SHA-256 verified (`sha2`) before unpack. Indeterminate progress (stage + bytes when known).
- **Child env**: inherit parent env; set `LD_LIBRARY_PATH=<bin-dir>` **for the child only** if the preflight `--help` probe fails without it.

## Success Metrics
- [ ] All spec AC1–AC10 (see spec Success Criteria)
- [ ] Fresh-clone `cargo build --release` + `cargo test` green with no libtorch/weights/env
- [ ] Probe evidence recorded: pinned binary transcribes a known clip with Nano (and Full if downloaded) before GUI work merges
- [ ] Documentation complete (README: setup, cache layout, flip conditions)

## Phases (Machine Readable)

<!-- REQUIRED: porch uses this JSON to track phase progress. Update this when adding/removing phases. -->

```json
{
  "phases": [
    {"id": "phase_1", "title": "Probe upstream binary + core seam & store"},
    {"id": "phase_2", "title": "CliTranscriber + ffmpeg preparer + job runner"},
    {"id": "phase_3", "title": "egui app: picker, progress, transcript, save"},
    {"id": "phase_4", "title": "Downloads, docs, e2e verification"}
  ]
}
```

## Phase Breakdown

### Phase 1: Probe upstream binary + core seam & store
**Dependencies**: None. **Status**: completed

> Probe evidence (2026-12-10): zip v2.0.0 SHA-256 `6b42ca38…89248927` (125.7 MB) → `transcribe` v2.0.0, RUNPATH `$ORIGIN/libtorch/lib` (flatten zip contents into cache `bin/` works). Nano model (869.8 MB safetensors) + ffmpeg extraction of upstream fixture `sample2.wav` (24 kHz→16 kHz mono) → stdout exactly `The quick brown fox jumps over the lazy dog.` (exit 0, ~2.1 s wall). Also passes from another cwd and with a space in the path. No `LD_LIBRARY_PATH` needed.

#### Objectives
De-risk the one unknown (does the pinned prebuilt binary actually run here and match the documented CLI contract?) and land the backend-neutral core with tests — before any GUI code (GLM consultation gate).

#### Deliverables
- [ ] Probe (recorded in `codev/reviews/` working notes → final Review): download `transcribe-linux-x86_64.zip` v2.0.0 (131,799,151 bytes; record SHA-256), unpack; download Nano model dir (0.9 GB); `ffmpeg` a short known-voice clip to 16 kHz mono WAV; run `transcribe -m <nano> --language auto <wav>`; transcript on stdout matches expected text; `--help` probe + missing-lib behaviour (exit 127?) documented; decide child `LD_LIBRARY_PATH` need.
- [ ] Crate skeleton: `src/domain.rs` (types below), `src/store.rs` (`ModelStore`: cache root, binary resolution order, model dirs, `check_ready` → typed errors, 4-file completeness), `src/render.rs` (`render_txt(&Transcript) -> String`, pure fn).
- [ ] `MockTranscriber` (canned events, configurable delay) + `FakeMediaPreparer` for tests.
- [ ] Unit tests: store path resolution (env override > beside-exe > cache), `check_ready` error cases with temp dirs, `render_txt` exact output, mock event sequence.
- [ ] `.gitignore` additions: `target/`, cache dirs, downloaded artifacts.

#### Domain types (the seam — refined from all 5 consultations)
```rust
enum ModelSize { Nano, Full }                       // Nano default
enum Language { Auto, Code(String) }                // v1 UI: Auto (default) + explicit codes
enum TranscriptMode { Verbatim, Clean }             // v1 UI: Verbatim default
struct TranscribeRequest { media: PathBuf, model: ModelSize, language: Language, mode: TranscriptMode, word_timestamps: bool /*false in v1*/ }
struct Word { text: String, start: Duration, end: Duration }
struct Segment { text: String, start: Duration, end: Duration, words: Vec<Word> }
struct Transcript { text: String, detected_language: Option<String>, words: Option<Vec<Word>>, segments: Vec<Segment>, model_used: ModelSize, duration: Option<Duration> }
struct Capabilities { word_timestamps: bool, segments: bool }
enum Stage { ExtractingAudio, LoadingModel(ModelSize), Transcribing, Done }
enum JobEvent { Stage(Stage), Log(String), Completed(Result<Transcript, TranscribeError>) }
enum TranscribeError { Cancelled, Unsupported(&'static str), BackendNotFound{path}, BackendFailed{exit:Option<i32>,stderr_tail:String}, InvalidOutput(String), ModelMissing{dir}, Io }
struct CancelToken(Arc<AtomicBool>)                 // clone; cancel() / is_cancelled()
trait MediaPreparer: Send+Sync { fn prepare(&self, src:&Path, dst_wav:&Path, cancel:&CancelToken, emit:&mut dyn FnMut(JobEvent)) -> Result<(), TranscribeError> }
trait Transcriber: Send+Sync {
    fn capabilities(&self) -> Capabilities;
    fn check_ready(&self, model: ModelSize, store:&ModelStore) -> Result<(), TranscribeError>;
    fn transcribe(&self, req:&TranscribeRequest /*prepared wav*/, cancel:&CancelToken, emit:&mut dyn FnMut(JobEvent)) -> Result<Transcript, TranscribeError>;
}
```
Notes: extraction stays *outside* `Transcriber` (Codex/GLM seam); `word_timestamps` requested-but-unsupported returns `Unsupported`, never silent data loss (Kimi); progress is stage/log only — no fake percentages (Codex/Kimi/GLM).

#### Acceptance Criteria
- [ ] Probe evidence written down (commands + outputs + SHA-256) in the phase commit / review notes
- [ ] `cargo test` green (store resolution, preflight errors, render, mock)
- [ ] `cargo build --release` green with no env vars set

#### Test Plan
- **Unit**: as above, using `tempfile` dirs; env-override tests must not leak env between tests (serial or explicit save/restore).
- **Manual**: probe step itself (real binary + Nano on known clip).

#### Rollback Strategy
Delete crate skeleton; probe artifacts live only in the cache dir (gitignored).

#### Risks
- **Risk**: Upstream zip layout/libs differ from README (files-not-together, rpath).
  - **Mitigation**: probe first; Phase 2 child env uses cache `bin/` layout exactly as probed; preflight prints resolved path + expected layout.

---

### Phase 2: CliTranscriber + ffmpeg preparer + job runner
**Dependencies**: Phase 1. **Status**: completed

#### Objectives
The real v1 pipeline minus GUI: file → WAV → transcript, with cancel-kill, orphan/leak-proofing, and stub-proven process handling.

#### Deliverables
- [ ] `FfmpegMediaPreparer`: fixed argv `ffmpeg -hide_banner -i <src> -vn -ac 1 -ar 16000 -f wav <dst>` (no shell), stderr drained on its own thread, cancel → kill+reap.
- [ ] `CliTranscriber`: fixed argv `transcribe -m <dir> --language <auto|code> [--transcript-mode clean] <wav>`; stdout/stderr drained on separate threads (pipe-full deadlock-proof); stdout trimmed = transcript; non-zero exit or empty stdout → `BackendFailed{exit, stderr_tail}`; cancel polls ≤50 ms → kill child (process-group where available) → reap → `Cancelled`.
- [ ] Job runner (`src/runner.rs`): one worker thread owns backend+preparer, FIFO single job; per-job `TempDir` (removed on success/error/cancel); emits `JobEvent`s over mpsc; `CancelToken` shared with GUI.
- [ ] Optional env-gated integration test (`TRANSCRIBE_BIN` + `COHERE_TRANSCRIBE_CACHE` set): real binary + Nano on fixture wav → expected substring. Skipped (not failed) when env absent.
- [ ] Stub-executable tests: fake `transcribe`/`ffmpeg` shell scripts or small Rust stub binaries asserting argv (model dir switches Nano↔Full, language flag), stdout→text, stderr→Log events, exit≠0 mapping, cancel-kill terminates a sleeping stub.

#### Acceptance Criteria
- [ ] Spec AC2, AC5, AC8 at pipeline level (no GUI): stub tests + env-gated real test recipe proven in Phase 1 probe
- [ ] No leaked temp dirs or child processes after success/error/cancel in tests (assert temp dir gone; stub writes a marker only if not killed)
- [ ] All tests pass; clippy clean-ish (no warnings introduced)

#### Test Plan
- **Unit/integration**: stub-executable suite above (in `tests/`).
- **Manual**: re-run Phase 1 probe through the new code path if Nano present.

#### Rollback Strategy
Revert phase commit; Phase 1 core + mock remain usable.

#### Risks
- **Risk**: Pipe deadlock or zombie child on cancel.
  - **Mitigation**: separate drain threads; child guard struct (kill on drop); `wait()` always called after kill.

---

### Phase 3: egui app: picker, progress, transcript, save
**Dependencies**: Phase 2. **Status**: completed

#### Objectives
The actual desktop app a user touches — still thin: all logic stays in runner/store/render; the GUI is a view over `JobEvent`s.

#### Deliverables
- [ ] `eframe` app: file picker (`rfd` xdg-portal) + drag-and-drop + typed-path fallback; video/audio extension filter (mp4,mkv,webm,mov,avi,m4v,mp3,wav,flac,ogg,m4a).
- [ ] Controls: model selector (Nano default / Full), language (Auto default, explicit codes list), mode (Verbatim/Clean), Transcribe + Cancel buttons with correct enable/disable from preflight + job state.
- [ ] Status area: current `Stage`, scrolling stderr `Log` lines, error banner surfacing typed errors (incl. `stderr_tail`).
- [ ] Transcript view (scrollable, selectable/copyable text); Save button → `<stem>.txt` beside source via `render_txt`; “saved to …” confirmation.
- [ ] Preflight on launch and on model switch: refresh `check_ready`; missing pieces show exact repair hint (Phase 4 adds one-click download; until then, show cache paths + URLs).
- [ ] GUI never blocks: worker thread per job; events drained each frame via `try_recv` + `request_repaint`.
- [ ] Manual smoke on this machine: launch, pick the existing sample video/wav in `~/Documents/hdd/notebook` (or fixture), cancel mid-run, re-run to completion with mock if no weights yet.

#### Acceptance Criteria
- [ ] Spec AC2–AC7 at GUI level
- [ ] App starts from a different cwd; binary/model resolution identical to CLI behaviour
- [ ] No GTK/WebKit compile dependency introduced (verify `cargo tree` if in doubt; `ldd` sanity optional)

#### Test Plan
- **Unit**: GUI state machine extracted pure-ish where practical (job-state transitions from events); rendering/save covered in Phase 1–2.
- **Manual**: launch + picker + cancel + save smoke (documented in Review with screenshots/logs if feasible headless — otherwise terminal transcript of the smoke steps).

#### Rollback Strategy
Revert phase commit; pipeline (Phase 2) still usable via tests/env-gated binary.

#### Risks
- **Risk**: `rfd`/portal fails on this desktop session.
  - **Mitigation**: drag-drop + typed path are first-class fallbacks in the same phase; portal failure must degrade, not block.

---

### Phase 4: Downloads, docs, e2e verification
**Dependencies**: Phase 3. **Status**: completed — evidence: fresh-cache e2e (`tests/download_e2e.rs`, DOWNLOAD_E2E=1) downloaded pinned binary+Nano into empty `COHERE_TRANSCRIBE_CACHE` and transcribed fixture in 171s; `cargo test` 34 passed (3 consecutive runs after ETXTBSY spawn-retry fix in childproc); clippy clean; `cargo build --release` ok (17MB binary). Full-model e2e NOT run (4.3GB download deferred; selection/cache logic covered by stub tests).

#### Objectives
Close the setup loop (one-click fetch of pinned binary + both models into the cache) and prove the whole spec end-to-end.

#### Deliverables
- [x] `ModelStore::ensure` downloads on the worker thread: transcribe zip (pinned release, SHA-256 verify via `sha2`, unpack to `bin/`), model files for the requested size (4 files from HF resolve URLs into `models/nano|full/`), stage/log events during download; partial downloads never satisfy `check_ready` (completeness = all 4 files present; re-download overwrites).
- [x] “Download missing pieces” button enabled exactly when preflight fails; after download, preflight re-runs automatically.
- [x] `README.md`: what it is, setup (ffmpeg prerequisite), cache layout + env overrides, Nano-vs-Full/RAM table, build/test commands, backend flip conditions, SPIR trail pointers.
- [x] E2E verification (AC9): Nano (and Full if already downloaded) on a short known clip via the GUI path’s pipeline; result recorded in Review.
- [x] `codev/resources/arch-critical.md` + `lessons-learned.md` updated with durable facts (seam, cache layout, pin) per SPIR Review routing.

#### Acceptance Criteria
- [x] Spec AC1 + AC9 verified fresh: clean target dir build/test; e2e transcript matches expected text
- [x] README commands actually run as written
- [x] Review document (Phase R) written next; plan statuses updated to completed

#### Test Plan
- **Unit**: download URL/path mapping per `ModelSize`; checksum-mismatch path (fixture bytes) rejected.
- **Manual/e2e**: fresh-cache download of Nano in a temp cache root via `COHERE_TRANSCRIBE_CACHE`, then transcribe fixture.

#### Rollback Strategy
Downloads are cache-only (gitignored); code revert leaves Phases 1–3 intact with manual-setup instructions.

#### Risks
- **Risk**: HF/GitHub URL or release asset naming drifts.
  - **Mitigation**: pinned tag + recorded SHA-256; failure surfaces as typed error with the URL attempted.

---

## Dependency Map
```
Phase 1 (probe + seam/store) ──→ Phase 2 (cli+ffmpeg+runner) ──→ Phase 3 (egui) ──→ Phase 4 (downloads/docs/e2e)
```

## Resource Requirements
- Dev machine: Rust 1.93, ffmpeg, git (all present). Network for one-time probe/downloads (~1 GB Nano + 132 MB binary; Full 4.3 GB optional).
- No GPU required (libtorch CPU backend); 30 GB RAM covers Full (~13 GB) with headroom.

## Integration Points
### External Systems
- **ffmpeg** (system binary): media extraction. Phase 2. Fallback: typed preflight error.
- **Upstream `transcribe` release zip** (GitHub, pinned v2.0.0): Phase 1 probe / Phase 4 download. Fallback: `TRANSCRIBE_BIN` override.
- **Hugging Face model files** (`resolve/main`): Phase 4 download. Fallback: manual placement into cache dirs (documented).

### Internal Systems
- `ModelStore` is the single source of truth for paths; GUI, runner, backends never guess paths.

## Risk Analysis
| Risk | Probability | Impact | Mitigation | Owner |
|------|------------|--------|------------|-------|
| Prebuilt binary doesn't run as documented here | Low | High | Phase 1 probe gate before GUI code | Builder |
| rfd/portal unavailable on this desktop | Low | Med | Drag-drop + typed path fallback in Phase 3 | Builder |
| Pipe deadlock / orphan children | Low | Med | Drain threads, child guard, stub tests | Builder |
| Download URLs drift | Low | Low | Pinned tag/SHA-256, typed errors with URL | Builder |

## Validation Checkpoints
1. **After Phase 1**: probe evidence + `cargo test` green (seam/store/render/mock)
2. **After Phase 2**: stub suite green; env-gated real-binary test recipe works
3. **After Phase 3**: manual GUI smoke (pick → cancel → complete → save)
4. **Before Review**: fresh-cache e2e with Nano downloads + transcribes expected text (AC9)

## Monitoring and Observability
- App surfaces backend stderr as Log lines in the GUI; typed errors carry `stderr_tail` and exit codes. No telemetry (local-only app).

## Documentation Updates Required
- [x] README.md (Phase 4)
- [x] arch-critical / lessons-learned routing (Review phase per SPIR)
- [x] Spec/plan status updates per phase (this file)

## Expert Review
**Date**: 2026-12-10 (pre-spec architecture consultation; see spec Consultation Log)
**Models**: Codex (gpt-5.6-terra), DeepSeek V4 Pro, GLM-5.4, Kimi K3.1 Pro, Gemini 4 Argon (agy substitute, quota-exhausted)
**Key Feedback**: unanimous Option 1; separate media-preparer seam; capabilities/segments in types; probe-before-GUI gate; preflight + resolution order; stub/Mock testing; no fake progress percentages.
**Plan Adjustments**: all folded into phases/seam above. Deviation from full SPIR: one up-front consultation on the irreversible decision instead of per-gate rounds (recorded in spec Notes); plan receives a review pass in the Review document.

## Approval
- [x] User approved proceeding with Option 1 (2026-12-10)
- [x] Expert consultation complete (spec log)
- [x] Technical Lead Review — n/a (single-user project)

## Change Log
| Date | Change | Reason | Author |
|------|--------|--------|--------|
| 2026-12-10 | Initial plan | SPIR Plan phase for Spec 1 | Architect (OpenCode) |

## Notes
No time estimates (per SPIR). Each phase = one atomic commit `[Spec 1][Phase: <name>] feat: ...` before the next begins.
