# Specification: Video Transcription Desktop App (v1)

## Metadata
- **ID**: spec-2026-12-10-video-transcription
- **Status**: approved (user approved 2026-12-10 after multi-model consultation)
- **Created**: 2026-12-10
- **Feature**: 1 — `codev/specs/1-video-transcription.md`

## Clarifying Questions Asked
1. *Inference backend?* Options: (1) prebuilt Rust CLI subprocess, (2) Rust libtorch library, (3) Python sidecar, (4) Cohere Cloud API.
   **Answer**: Eliminate 3 and 4. Consult agy, Codex, DeepSeek-Pro subagent and other subagents on 1 vs 2, then report back.
2. *Project location?* **Answer**: New folder (not the noisy `notebook/` dir).
3. *SPIR consultation handling?* **Answer**: Consult as described in Q1; Codex is installed.
4. *Model size?* **Answer**: Both available; **Nano (0.45B) is the default**, Full (2B) selectable, both cached on disk side by side.
5. *Proceed with Option 1?* (after unanimous 5–0 consultation) **Answer**: Proceed.

## Baked Decisions (fixed; do not re-litigate)
- Language/platform: **Rust desktop app**, Linux first (x86_64 dev machine), portable seams for later.
- Input: user picks a **video file from local disk**; audio is extracted locally. No uploads, no cloud, no Python (eliminated by user).
- Model: **CohereLabs/cohere-transcribe-2.0** (2B) and **cohere-transcribe-2.0-nano** (0.45B); Nano default, Full selectable, both cached side by side.
- Backend (v1): **Option 1 — prebuilt `transcribe` CLI** from `second-state/cohere_transcribe_rs` releases, run as a child process behind a backend-neutral interface. Option 2 (in-process libtorch library) is **deferred**, not rejected forever.
- Process: **Codev + SPIR** (Specify → Plan → Implement → Review) drives all work; this project is expected to grow much bigger than v1, so v1 must keep clean seams (media preparation, transcription backend, model store, job runner, rendering/export) without building them prematurely.
- Consultation for the 1-vs-2 decision: 5 lanes (see Consultation Log). Unanimous for Option 1.

## Problem Statement
Turning a recorded video into text today means uploading private recordings to a cloud service or wiring together CLI tools by hand. The user wants a small local desktop app: pick a video, get its transcript, done — running the open-weight Cohere Transcribe 2.0 model entirely on their own machine.

## Current State
No such app exists in this project (greenfield). The model exists as: (a) a Python `transformers` model on Hugging Face, (b) a Rust implementation (`cohere_transcribe_rs`) shipping a CLI + library + HTTP server, with prebuilt Linux release zips containing bundled libtorch runtime libraries.

## Desired State
- User launches the app, picks a video file from disk (file dialog), optionally chooses Nano (default) or Full and a language (Auto default), presses Transcribe.
- App extracts 16 kHz mono audio with ffmpeg, runs the local Cohere model, shows live stage/log progress, supports Cancel, and displays the transcript.
- Transcript can be **saved as a `.txt`** next to the video (same stem) — v1 export format; SRT/VTT are future formats behind the same render seam.
- Missing runtime pieces (ffmpeg, `transcribe` binary/libs, model weights) are detected by a preflight check with a precise, actionable message — never a silent hang or crash.
- With no models downloaded, the app still builds, tests (mock/stub backends), and explains exactly what to download and from where.

## Stakeholders
- **Primary user**: the project owner (local Linux workstation, 30 GB RAM, GTX 1660 Ti — model runs CPU via libtorch backend regardless).
- **Technical team**: AI builders following SPIR in this repo.

## Success Criteria
- [ ] AC1: `cargo build --release` succeeds on a fresh clone with **no libtorch, no Python, no env vars** — pure Rust + system ffmpeg at runtime only.
- [ ] AC2: Picking a video (mp4/mkv/webm/mov…) and pressing Transcribe produces the spoken-text transcript in the GUI, using ffmpeg audio extraction + local `transcribe` CLI.
- [ ] AC3: Model choice Nano (default) / Full works; both model dirs coexist in one cache; switching only changes which dir is passed to the backend.
- [ ] AC4: Language Auto (default) works; explicit language codes are at least not broken by the UI seam.
- [ ] AC5: Cancel during extraction/transcription kills child processes, reaps them, removes temp audio, and returns the UI to idle — no orphans.
- [ ] AC6: Transcript saves as `<video-stem>.txt` beside the source video.
- [ ] AC7: Missing ffmpeg/binary/model is reported before enabling Transcribe, with the exact missing item and expected layout.
- [ ] AC8: `cargo test` passes with no model weights and no `transcribe` binary (mock + stub-executable tests cover argument building, stdout/stderr handling, non-zero exit, cancel-kill, txt rendering).
- [ ] AC9: Optional end-to-end proof: with Nano weights present, transcribing a short known clip yields the expected sentence (recorded in the Review).
- [ ] AC10: SPIR trail complete: spec (this file), plan, review with lessons learned, phase commits in git.

## Constraints
### Technical
- Transcription engine is the pinned upstream prebuilt `transcribe` binary (release zip, checksum recorded); its stdout = transcript text, stderr = logs, exit status always checked.
- Video containers are not decoded by the backend; **ffmpeg extraction to 16 kHz mono WAV is mandatory** in both v1 and any future backend.
- Full model needs ~4.3 GB download / ~13 GB RAM; Nano ~0.9 GB / ~4 GB RAM. Both must be cacheable side by side.
- One transcription job at a time in v1 (FIFO worker); GUI thread never blocks on inference.
### Business / Process
- All development via Codev/SPIR documents in `codev/`; each implementation phase ends with a commit.
- Local-only processing: no network call may carry user audio/text. (Downloading model weights/binary from public release URLs is setup, not user data.)

## Assumptions
- ffmpeg is available on the target machine (true on dev machine; preflight will verify).
- Upstream continues to publish Linux x86_64 release zips for `cohere_transcribe_rs` (pin one release + SHA-256 for v1; flip condition covers this).
- User is comfortable with a first-run model download step (Nano default keeps it < 1 GB).

## Solution Approaches
### Approach 1 (CHOSEN): Prebuilt CLI behind a `Transcriber` interface
**Description**: Rust GUI → media preparer (ffmpeg → temp WAV) → job runner (one worker thread) → `CliTranscriber` spawning the pinned prebuilt `transcribe -m <model-dir> --language <lang> <wav>`, stdout parsed as transcript. `MockTranscriber`/stub executable for tests. Model/binary resolution + preflight in one store module.
**Pros**: Trivial `cargo build` (no libtorch/env/rpath); crash isolation (child kill = clean cancel, GUI survives OOM); model reload per job is ~0.2 s Nano / ~0.6 s Full warm (negligible); future backends (server mode, in-process libtorch) drop in behind the same interface; CI tests need no weights.
**Cons**: stdout/stderr is a text contract (mitigate: pin release, confine parsing to one module, golden/stub tests); per-file model reload (acceptable in v1, flip condition below); progress is stage/log-level, not trustworthy percentages.
**Complexity**: Low. **Risk**: Low-Medium.

### Approach 2 (DEFERRED): In-process libtorch library
**Description**: Depend on a `cohere_transcribe_rs` git checkout; load `Model` once in-process behind a mutex.
**Pros**: No per-file reload; native word timestamps; structured errors.
**Cons**: Every clone/CI needs libtorch + `LIBTORCH`/`LIBTORCH_BYPASS_VERSION_CHECK=1`/rpath plumbing, long `tch` build, pinned git rev (crates.io version predates Transcribe 2.0); blocking FFI cannot be cancelled without killing the GUI; 13 GB crash takes the app down.
**Complexity**: High. **Risk**: High for v1. Revisit when build cost falls or a feature (batch queue, structured timestamps, streaming partials) requires it.

### Approach 3 (ELIMINATED by user): Python sidecar (transformers+torch)
Eliminated: heavyweight Python env, not Rust-based at runtime.

### Approach 4 (ELIMINATED by user): Cohere Cloud API
Eliminated: uploads private audio, needs API key/internet/cost; HF model is not served by HF Inference Providers.

## Open Questions
### Critical (blocks progress)
- None blocking. (Backend decision resolved by consultation + user approval.)
### Important (affects design — resolved in Plan, not blocking Spec)
- [ ] GUI toolkit choice (egui vs Tauri vs gtk) — Plan decides; requirement is “extremely simple” + no heavy native deps.
- [ ] Model/binary acquisition UX: in-app download vs setup script vs manual — Plan decides; requirement is a clear preflight message either way.
### Nice-to-know
- Word timestamps / SRT-VTT export timing; diarization/translation — explicitly future specs.

## Performance Requirements
- Warm model load ≤ ~1 s/job (upstream figures); transcription at ≫1× realtime on CPU for Nano (upstream: ~24–187× realtime depending on hardware/backend).
- GUI remains responsive during jobs (worker thread + channel events drained per frame).
- Cancel takes effect ≤ ~1 s (child kill + reap) and frees the 4–13 GB child memory.

## Security Considerations
- Local-only inference; user media never leaves the machine. Only public, pinned, checksum-verified artifacts (model weights, transcribe zip) are fetched during setup.
- Child processes spawned with fixed argv (no shell), user paths passed as arguments; temp WAVs in per-job temp dirs removed on every exit path.

## Test Scenarios
### Functional
1. Happy path (mock/stub): pick video → stages Extracting→Transcribing→Done → transcript shown → Save writes `<stem>.txt`.
2. Nano default; switch to Full → backend receives the Full model dir; both dirs coexist in cache.
3. Cancel during (mock) transcription → Cancelled, children killed/reaped, temp dir gone, UI idle.
4. Preflight failures: ffmpeg missing / binary missing / model files missing → exact actionable error, Transcribe disabled.
5. Backend non-zero exit / empty stdout → typed error surfacing stderr tail; UI recovers.
6. Real-clock proof (optional, env-gated): short wav through pinned binary + Nano weights → expected text.
### Non-functional
1. Fresh-clone `cargo build --release` + `cargo test` with no libtorch/weights/env.
2. Run from a different cwd and from a path containing spaces (binary/lib resolution, child `LD_LIBRARY_PATH` only for the child if needed).

## Dependencies
- Rust stable (egui stack — see Plan), system `ffmpeg`.
- Upstream runtime artifacts: `cohere_transcribe_rs` release zip (Linux x86_64) + HF model dirs `CohereLabs/cohere-transcribe-2.0-nano` / `…-2.0` (config.json, processor_config.json, tokenizer.json, model.safetensors each).

## References
- Model: https://huggingface.co/CohereLabs/cohere-transcribe-2.0
- Rust implementation: https://github.com/second-state/cohere_transcribe_rs (v2.0.0; Linux x86_64 zip 131,799,151 bytes)
- Consultation brief + raw verdicts: `/tmp/opencode/consult-0001-prompt.md`, `consult-{codex,deepseek,glm,kimi,gemini-substitute}.md` (ephemeral; conclusions recorded below)

## Risks and Mitigation
| Risk | Probability | Impact | Mitigation |
|------|------------|--------|------------|
| CLI stdout/stderr contract brittle | Med | Med | Pin release + SHA-256; confine parsing to `CliTranscriber`; stub-executable tests (args, exit codes, stderr relay, cancel-kill) |
| Binary/libs/model missing on user machine | Med | High | Single resolution point (env override → beside exe → cache), preflight `--help` + 4-file check, exact repair message |
| Orphaned ffmpeg/transcribe or leaked temp WAVs | Low | Med | One FIFO worker; RAII temp dir; child guard killed+reaped on cancel/exit |
| Upstream stops shipping prebuilt Linux zips | Low | High | Flip condition: implement `LibtorchTranscriber`/server backend behind same trait; until then pinned zip is vendored by checksum into cache |
| Full model OOM on small machines | Low | Med | Nano is default; Full is opt-in with its RAM noted in UI/docs |

## Expert Consultation
**Date**: 2026-12-10. **Lanes**: Codex CLI (gpt-5.6-terra via latest `npx @openai/codex`), DeepSeek V4 Pro subagent, GLM-5.4 subagent, Kimi K3.1 Pro subagent, Gemini 4 Argon subagent (substitute — `agy` CLI returned 429 quota-exhausted, ~92 h reset; disclosed, not faked).
**Question**: Option 1 (prebuilt CLI) vs Option 2 (libtorch library) for v1.
**Result**: **5–0 for Option 1.** Convergent reasoning: build reliability on fresh clones (no libtorch/env/rpath tax), negligible warm reload cost, killable/crash-isolated child process, testability without weights. Divergent contributions folded into this spec/plan: separate media-preparer seam (Codex); capabilities + segments + worker-owned backend (Kimi); pre-probe of the pinned binary and resolution order + child-only `LD_LIBRARY_PATH` (GLM); preflight `check_ready`, `TempDir` job ownership, process-group kill (Gemini substitute); golden-file parsing tests + event-enum progress (DeepSeek).
**Flip condition (all lanes agree)**: move to server-mode or in-process backend when batch/queue UX, structured word timestamps, streaming partials, or upstream packaging changes make the CLI contract the bottleneck — the trait seam makes that a one-backend change.

## Approval
- [x] User (product owner) approved Option 1 and v1 scope, 2026-12-10
- [x] Expert consultation complete (5 lanes, above)
- [ ] Technical Lead Review — n/a (single-user project; architect = user)

## Notes
SPIR deviation, explicit: consultation was run once, up front, on the one irreversible architecture decision (backend), rather than separately at every spec/plan gate. The Plan phase receives its own review pass in the Review document. Future specs (v2: queue/timestamps/SRT) re-run full SPIR consultation at their gates.
