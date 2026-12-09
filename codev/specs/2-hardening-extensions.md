# Spec 2 — Hardening, Multi-Platform, Extendability Seams

> SPIR iteration 2. Builds on `codev/specs/1-video-transcription.md` (Spec 1, shipped).
> Source of requirements: re-consultation 0002 (`/tmp/opencode/review-0002-consolidated.md`) —
> DeepSeek, GLM-5.4, Kimi, Gemini (agy substitute) reviewed Spec 1 as built; Codex quota-failed
> (disclosed, no verdict faked). Verdicts split 2–2 ("fine for v1" vs "needs fixes before done").
> User decision (2026-12-10): fix **all** findings, as Spec 2 under SPIR.

## Problem statement

Spec 1's happy path is proven (real binary, fresh-cache e2e, 34 tests), but the review found:
two wrong-file GUI bugs, a missing ffmpeg preflight (AC7 was ticked without it), lifecycle gaps
(window-close orphans children, worker panic wedges UI, GUI-thread readiness probe), non-transactional
installs (interrupted unpack wedges the cache with no repair path; model weights unpinned), Linux-only
hardcoding that is now cheap to fix (upstream v2.0.0 ships `linux-aarch64` and `macos-aarch64` assets),
and seam widenings needed before the planned growth (queue, server/libtorch backend, word timestamps/SRT,
more providers). Several Spec 1 documents also overclaim what the code does; those records are corrected here.

## Baked decisions

- Spec 2 is a hardening/extension iteration, not a rewrite: module structure, trait seams, cache
  layout, and the CLI binary backend stay. Extension points are widened at proven pressure points only.
- **No fake progress:** downloads gain real Content-Length-based reporting; transcription still
  reports stage + log (no fabricated percentage). Readiness moves off the GUI thread to the worker.
- **Worker-owned backends:** one persistent worker thread owns the preparer+transcriber (constructed
  inside the worker via a factory), receives commands (`Transcribe`/`CheckReady`/`Cancel`/`Shutdown`),
  and tags every event with a `JobId`. This is the queue/batch/server/libtorch on-ramp.
- **Transactional, verified installs:** binary unpack goes to a staging dir and promotes atomically
  (old dir swapped out, `.complete` sentinel); a corrupt install is repairable from the UI.
  Model files are pinned by HF revision + exact size, and `model.safetensors` additionally by SHA-256.
- **Per-platform artifacts:** `(target_os, target_arch)` → (zip name, SHA-256) table built from the
  upstream v2.0.0 release digests. Unsupported targets fail with a clear message instead of
  downloading a Linux ELF. Windows support is ready in our code but remains **blocked upstream**
  (no Windows binary published) — documented, not faked.
- **Word timestamps now:** the pinned CLI already prints them (`--word-timestamps`: transcript text,
  then `start end word` lines — probed 2026-12-10). Parse into `Transcript.words`, expose via
  `Capabilities`, render SRT/VTT from timestamps. No new backend needed.
- Library users must be able to build headless: GUI deps (`eframe`/`rfd`) move behind a default `gui`
  Cargo feature; the bin requires it.
- Docs are part of the deliverable: Spec 1 review/README/arch claims that the code didn't meet
  (ffmpeg preflight, process-group kill, "GUI thread never blocks", "weights checksum-verified")
  are corrected; `cargo fmt --check` must pass.

## Acceptance criteria

- [ ] AC1 — No wrong-file paths: the typed path field is the single source of truth for the selected
  media (Browse/drop fill it; editing it always wins). Save writes to the *transcribing job's* source
  file, never the currently-selected one; saving over an existing `.txt` requires explicit confirmation
  (or Save-As). Regression tests cover Browse→edit and change-selection-before-save logic.
- [ ] AC2 — ffmpeg is preflighted: readiness (binary + model + ffmpeg) is checked before Transcribe is
  enabled and reported with the missing tool named and cache path shown. Spec 1 AC7 becomes true.
- [ ] AC3 — Lifecycle is safe: readiness checks run on the worker (never the GUI thread, with timeouts);
  a panicked/disconnected worker transitions the UI to Idle with an error instead of wedging in
  "Running"; closing the window cancels in-flight work (on_exit); subprocess cancel kills the whole
  process group on Unix (direct child fallback elsewhere) and reaps it.
- [ ] AC4 — Installs are transactional and repairable: unpack-to-staging + atomic promote; interrupted
  unpack never leaves a half-installed `bin/` counted as present; the UI offers download/repair for
  `BackendNotFound`, `ModelMissing`, **and** corrupt-binary `BackendFailed`; downloads verify
  Content-Length, stream SHA-256 (no whole-file RAM read), and honour cancel between timed reads.
- [ ] AC5 — Models are pinned: HF URLs use the exact revision; each expected file is size-checked
  (non-empty is no longer sufficient), `model.safetensors` is SHA-256-checked; a mismatched existing
  file is re-downloaded. README claims match reality.
- [ ] AC6 — Multi-platform ready (as far as upstream allows): per-OS/arch artifact table
  (linux-x86_64, linux-aarch64, macos-aarch64 with published digests); `EXE_SUFFIX` binary naming;
  platform cache dirs (`%LOCALAPPDATA%`, `~/Library/Caches`, XDG); Windows console-flash suppression
  and `windows_subsystem`; ETXTBSY retry matched per-OS; zip symlinks reconstructed on Unix;
  test suite compiles on Windows (`cfg(unix)` stub suite); rename-over-existing works on Windows.
  Linux x86_64 remains fully proven end-to-end (real + fresh-cache tests); other platforms are
  code-ready and honestly labelled unverified.
- [ ] AC7 — Extendable seams widened: `JobId` on all job events; persistent worker owning a
  factory-built backend (non-`Send` in-process models fit); `check_ready` owned by the backend
  (no dual-store parameter); model metadata lives in a descriptor/manifest (id, repo, revision,
  artifact sizes/hashes) instead of Cohere specifics baked into enums; `JobSpec` carries
  `word_timestamps`; GUI consumes `Capabilities` (word-timestamp toggle enabled only when supported).
- [ ] AC8 — Word timestamps + SRT/VTT: CLI `--word-timestamps` output parsed into `Word`s
  (speaker field present, `None` for CLI); SRT and VTT renderers from segments-or-words with tests;
  GUI offers subtitle export alongside TXT save; mock backend capabilities stay honest.
- [ ] AC9 — UI/UX fixes: transcript pane is honestly read-only (selectable) with a Copy button;
  spinner while running/downloading; log auto-sticks to bottom; conflicting notice+error banners
  cannot show together; file/model/language controls disabled while a job/download is active;
  Full-model size cost shown next to the download action; picker failure surfaces a message.
- [ ] AC10 — Records corrected and gates green: `cargo fmt --check`, clippy, and full `cargo test`
  pass; previously-missing tests added (zip-slip, SHA mismatch, ffmpeg failure, model size mismatch,
  app path/save logic); Spec 1 review/arch/README overclaims corrected; Spec 2 review written with
  routing to HOT/COLD resources, per SPIR.

## Explicit non-goals (Spec 3+)

- The queue UI itself, `transcribe-server` backend, libtorch library backend, diarization producing
  speakers (schema field only), Windows/Intel-Mac binaries (blocked upstream), installers/packaging,
  download resume (Range requests), animated progress estimation for transcription.

## Risks retained

- macOS artifact runtime (`@rpath`/MLX libs, Gatekeeper quarantine) is unverified — table entry ships,
  labelled as such; first Mac user is the probe (per Spec 1 lesson).
- Full-model (4.3 GB) e2e still not run locally; its pins come from the HF API metadata.
