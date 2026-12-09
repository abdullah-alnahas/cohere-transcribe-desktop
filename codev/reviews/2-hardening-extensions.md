# Review — Spec 2: Hardening, Multi-Platform, Extendability Seams

> SPIR Review phase for `codev/specs/2-hardening-extensions.md`.
> Trigger: re-consultation 0002 on Spec 1 as built (DeepSeek V4 Pro, GLM-5.4,
> Kimi K3.1 Pro, Gemini 4 Argon standing in for quota-blocked agy; Codex CLI
> quota-failed — disclosed, no verdict faked). Verdicts split 2–2.
> User decision: fix **all** findings as Spec 2 (not a 1.1 patch).

## Summary

Every finding from review-0002 is addressed across five phases: GUI
wrong-file contract fixed and unit-tested, ffmpeg genuinely preflighted,
subprocess/download hardening (process-group cancel, timed probes, bounded
stderr ring, Content-Length progress, streaming SHA), transactional pinned
installs with UI repair, revision+size+SHA-pinned models, per-platform
artifacts and exe/cache-dir handling, and the extendability seams widened
(persistent factory-built worker, JobId-tagged events, manifest descriptor,
backend-owned readiness, CLI word timestamps → SRT/VTT). Linux x86_64 stays
proven end-to-end; other platforms are code-ready and honestly labelled
(unverified runtime; Windows blocked upstream — no binary published).

## Spec Compliance

- [x] **AC1 — No wrong-file paths.** Path field is the single source of truth
  (`effective_source`); saves bind to the completed job's own source with
  overwrite confirmation. Tests: `typed_edit_after_browse_always_wins`,
  `save_targets_completed_jobs_own_source`, `existing_output_requires_confirmation`. (Phase 1, `7f98f05`)
- [x] **AC2 — ffmpeg preflighted.** Preparer `check_ready` resolves ffmpeg
  (PATH / `FFMPEG_BIN`) and runs a timed `--version` probe; missing/broken
  states distinguished by tests. Spec 1 AC7 is now true (errata appended to
  the Spec 1 review). (Phases 1–2)
- [x] **AC3 — Lifecycle safe.** Readiness/capabilities run on the worker
  (never the GUI thread) with timed probes; backend panics are caught at the
  job boundary (`Completed(Err(Io))`, worker survives — `PanicTranscriber`
  test); channel disconnect degrades the UI to Idle+error; `on_exit`
  cancels work and shuts the worker down; Unix cancel kills the whole
  process group and reaps. (Phases 2, 4)
- [x] **AC4 — Transactional, repairable installs.** Verify-before-unpack,
  staging unpack, atomic promote, `.complete` sentinel, cached zip in
  `downloads/`; repair button covers `BackendNotFound`, `ModelMissing` and
  corrupt-binary `BackendFailed`; downloads stream-verify SHA-256 and
  report Content-Length percentages. Fresh-cache e2e: fresh-cache e2e passed in 188.20s into an empty cache (SHA-verified zip, transactional unpack, revision-pinned Nano with SHA-verified safetensors, fixture transcribed). (Phase 2)
- [x] **AC5 — Models pinned.** Revision-pinned HF URLs, exact per-file sizes,
  SHA-256 for `model.safetensors`; mismatches re-download
  (`verify_pinned_rejects_size_and_sha_mismatch`). README wording now matches
  (hash verified at download; runtime readiness is size-exact). (Phase 2)
- [~] **AC6 — Multi-platform ready (partial, honestly).** Per-OS/arch artifact
  table with upstream digests (linux-x86_64/aarch64, macos-aarch64), `EXE_SUFFIX`,
  platform cache dirs, Windows subsystem/`CREATE_NO_WINDOW`, per-OS ETXTBSY
  errno, Unix zip-symlink reconstruction, `cfg(unix)` stub suite. Linux x86_64
  proven; aarch64/macOS runtime unverified (no hardware here); Windows/Intel-Mac
  blocked upstream (no published binary — app errors clearly). (Phase 3)
- [x] **AC7 — Seams widened.** `JobId`-tagged `WorkerEvent`s; persistent
  worker owning factory-built backends (non-`Send` in-process models fit);
  backend-owned `check_ready(model)`; `ModelDescriptor`+`ModelSpec` manifest;
  `JobSpec.word_timestamps`; GUI gates the checkbox on worker-reported
  `Capabilities`. (Phase 4)
- [x] **AC8 — Word timestamps + SRT/VTT.** `--word-timestamps` probed then
  parsed (text block + `start end word` lines → `Word`s, `speaker: None`);
  SRT/VTT renderers with word-grouping and segment/plain fallbacks; GUI save
  trio; mock capabilities remain honest (`false` + typed `Unsupported`). (Phase 4)
- [x] **AC9 — UI/UX fixes.** Honestly read-only selectable transcript + Copy
  button; spinner while busy; stick-to-bottom log; error-else-notice banners;
  controls disabled while busy; model download cost shown; picker-failure
  message. (Phases 1, 4)
- [x] **AC10 — Records corrected, gates green.** `cargo fmt --check` passes,
  clippy clean, full test suite green 59 tests, clippy clean, fmt --check clean — all verified at close-out; previously-missing
  tests added (zip-slip, SHA mismatch, ffmpeg failure states, size mismatch,
  app path/save rules, worker panic survival); Spec 1 review errata appended;
  README/arch/lessons corrected and re-routed below. (Phase 5)

## Deviations

- **JobId tagging lives on `WorkerEvent`, not the internal `JobEvent`.**
  `JobEvent` remains the backend-internal stream from `run_job`'s pipeline;
  the runner tags every event into the GUI-facing `WorkerEvent{job_id, …}`.
  AC7's intent (every GUI-visible job event attributable) is met; the
  internal type stays simpler for backends.
- **agy again substituted by Gemini; Codex quota-failed** in re-consultation
  0002. Both disclosed in the consolidated report and spec; no verdict faked.
- **Full-model (4.3 GB) e2e still not run** — pins sourced from HF API
  metadata (revision, sizes, SHA-256); Nano remains the proven e2e path.
- **macOS/Linux-aarch64 runtime unverified** — no hardware available; first
  user on those platforms is the runtime probe (recorded in README table).
- `cargo fmt` was applied repo-wide in Phase 4, fixing Spec 1 formatting
  drift the consultation caught; fmt+clippy are now per-phase gates.

## Key Metrics

- Commits (Spec 2): `8ff657e` spec, `8dc02c2` plan, `7f98f05` gui-correctness,
  `2448226` process-download-hardening, `8a70147` multiplatform, `bd909ca`
  seams, plus this review commit.
- Diff through Phase 4: 17 files, +2362/−456 (incl. `Cargo.lock`).
- Tests: 59 passing in the default suite (43 lib + 4 app unit + 10 stub +
  2 env-gated e2e suites), up from 34 in Spec 1; headless lib build
  (`--no-default-features`) verified.
- Real-binary test vs populated cache: passed (1.90 s). Fresh-cache
  download e2e: fresh-cache e2e passed in 188.20s into an empty cache (SHA-verified zip, transactional unpack, revision-pinned Nano with SHA-verified safetensors, fixture transcribed).

## Timelog

- 2026-12-10: re-consultation 0002 + consolidated report; Spec 2 written from
  probes (word-timestamp format, GitHub release digests, HF revision/file
  metadata); Phases 1–4 implemented and committed same-day; Phase 5 docs,
  gates, and this review close the spec.

## Consultation Iteration Summary

| Lane | Model | Re-consultation verdict (0002) | Key contribution adopted |
|---|---|---|---|
| Codex CLI | — | quota-failed (disclosed) | n/a |
| DeepSeek | V4 Pro | fix-before-extending | selected-media precedence, worker-disconnect, per-platform table |
| GLM | 5.4 | needs fixes before done | measured probe cost, fmt gate, `--word-timestamps` already in CLI |
| Kimi | K3.1 Pro | needs fixes before done | docs-overclaim audit list |
| Gemini (agy sub) | 4 Argon | fix app state + unpack atomicity | transactional install, save-source binding |

Convergent majors (all fixed): wrong-file path/save contract, opaque
lifecycle (GUI-thread probe, window-close orphans, disconnect wedge),
non-atomic unpack + unpinned weights, missing ffmpeg preflight.

Avoidable iterations: none in implementation phase order; the one mid-phase
rework was `Result<_,()>` → `WorkerDrain` enum under clippy (Phase 4).

## Lessons Learned

### What Went Well
- Probing first again paid off: word-timestamp format, release digests, and
  HF pins were all verified facts before code depended on them.
- The persistent-worker refactor landed in one phase with the panic-survival
  and disconnect behaviours test-covered from the start.
- Sparse exact-size test files (`set_len`) made manifest tests instant.

### Challenges Encountered
- eframe 0.29 API surface had to be compile-verified piece by piece
  (`add_enabled_ui`, `on_exit`, `stick_to_bottom` — all exist as hoped).
- A garbled edit in Spec 1's ETXTBSY retry taught read-back verification;
  Phase 4's enum-under-clippy was the only lint-driven rework.

### What Would Be Done Differently
- Run `cargo fmt --check` from Phase 1 of every spec (now gated).
- Budget a screenshot-capable (xvfb) GUI smoke — still outstanding since Spec 1.

## Architecture Updates

- HOT (`arch-critical.md`) rewritten: worker/factory ownership, JobId-tagged
  events, manifest pins, transactional installs, per-platform artifacts,
  process discipline, `gui` feature.
- COLD (`arch.md`): component map, worker data flow, flip conditions,
  cache layout with `downloads/` + sentinel.

## Lessons Learned Updates

- HOT (`lessons-critical.md`): probe output formats before parsing; worker
  panic/disconnect survival patterns.
- COLD (`lessons-learned.md`): Spec 2 case notes (format probe, upstream
  asset reality, HF pinning, clippy enum pattern, fmt gate, eframe APIs).

## Technical Debt

- Job queue UI and `transcribe-server` backend remain Spec 3 (worker FIFO +
  factory are the ready seams); libtorch in-process backend likewise.
- Diarization: `Word.speaker` exists, always `None` from the CLI backend.
- Per-run model reload persists (~0.2–0.6 s) until the server backend.
- Transcript pane is read-only by design (editable persistence deferred).
- Download cancel is responsive between timed chunk reads, not instant
  mid-transfer; no resume (Range) support.
- macOS runtime (rpath/Gatekeeper) and Full-model e2e unverified.
- eframe still pinned 0.29; upgrade opportunistically.

## Follow-up Items

- Spec 3 candidates: queue/batch UI over the worker FIFO, `transcribe-server`
  backend (persistent weights, segments, lower latency), diarization
  speakers, editable transcript.
- Run Full-model e2e once a 4.3 GB download is acceptable; probe macOS /
  linux-aarch64 on real hardware when available.
- xvfb screenshot smoke for the GUI.
- Windows/Intel-Mac: nothing to do until upstream publishes binaries —
  the app already says so clearly.
