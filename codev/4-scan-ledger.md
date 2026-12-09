# Spec 4 — Detector Scan Ledger

Freeze HEAD: `87bbb9e` (Spec 3 review). Spec/plan: `37165b3`, `0254fe2`.
Rule for everything below: **tests are never edited**; every batch is gated by
`cargo test` + clippy + fmt, and reverted (never fixed forward) on failure.

## Freeze baseline (behaviour contract)

- Tree clean at `87bbb9e`.
- `cargo test`: **63 passed** (43 lib + 8 bin + 1 real_binary gated + 1 download_e2e gated
  + 10 stub_backends).
- `cargo fmt --check`: OK. `cargo clippy --all-targets`: 0 warnings.

## Deterministic detectors (report-only)

| Detector | Result |
|---|---|
| clippy `--all-targets` | 0 warnings — no dead-code/lints to act on |
| `cargo shear` | clean — every dependency is used |
| `cargo modules structure --lib` | clean tree, matches layout |
| `cargo modules orphans --lib` | 1 orphan: `app` (src/app.rs, bin-only module) — **whitelist**, expected |
| `jscpd@4 src --min-lines 5` | 11 files / 3018 lines, 3 clones, 1.13% dup (below) |
| codebase-memory graph | reindexed (687 nodes / 1768 edges); inbound-count Cypher returned identical aggregates per row in this dialect — **unusable as evidence**, discarded. Fallback: literal grep per suspect (stronger here anyway); compiler + full test suite gate every batch |

jscpd clones:

1. `render.rs` SRT/VTT formatting loops (≈10 lines) — evaluate dedupe in Phase 2.
2. `ffmpeg.rs` prepare ≈ `mock.rs` prepare — the mock is an intentional fake
   (`COHERE_TRANSCRIBE_MOCK` feature) → **whitelist, no action**.
3. `cli.rs` ≈ `ffmpeg.rs`: both map a nonzero child exit to
   `BackendFailed { exit, stderr_tail }` — evaluate a shared helper in Phase 2.

## Classified findings (grep-verified per item)

### DELETE (truly dead — zero callers anywhere incl. tests)

- `CliTranscriber::store()` accessor (`src/cli.rs:30`) — definition only.

### REMOVE unused derive

- `FakeMediaPreparer` `Default` derive (`src/mock.rs:72`) — no `::default()` anywhere.

### DEMOTE `pub` → `pub(crate)` (lib-internal only; unit tests are in-crate, integration tests unaffected)

| Item | Evidence |
|---|---|
| `Language::is_supported_code` (`domain.rs:85`) | unit tests only (in-crate) |
| `ModelStore::is_model_complete` (`store.rs:207`) | unit test only |
| `ModelStore::models_dir` (`store.rs:155`) | internal use only |
| `ModelStore::bin_dir` (`store.rs:151`) | lib-internal prod use (`download.rs`, `store.rs`) |
| `download::release_artifact_for` (`download.rs:57`) | lib-internal + unit tests |
| `download::transcribe_zip_url` (`download.rs:89`) | lib-internal + unit test |
| `ModelStore::check_ready` (`store.rs:213`) | prod `cli.rs`, unit tests; bin uses worker |
| `ModelStore::with_root_and_exe_dir` (`store.rs:140`) | unit test only |
| `JobRunner` + `JobRunner::new` (`runner.rs:137,142`) | zero uses outside `runner.rs` |

### WHITELIST (keep `pub` / keep as-is, with reason)

- `FfmpegMediaPreparer::new` — needed by `tests/stub_backends.rs` (separate crate;
  demoting would break unmodifiable tests). `::from_store` is prod-used by `app.rs`.
- Error variants + handlers, `mock.rs` (real mock-mode feature), eframe entrypoints
  (`main`, `App::update/on_exit`), `app` orphan module, `runner::drain_all` test helper.
- `ARTIFACT_*` consts are already private.

### EVALUATE in Phase 2 (behaviour-exact only, per-spot revert allowed)

- jscpd clone 1 (`render.rs` formatting) and clone 3 (shared `BackendFailed` mapping
  helper, e.g. in `childproc.rs`) — dedupe only if the shared form is strictly clearer.
- Simplification spots: none pre-approved. Any candidate must pass the simplify
  questions (same output/errors/side effects) and the unmodified test suite.

## Batch plan (one category per commit, < ~400 lines)

1. **demote+delete** — items above (visibility only + the one dead accessor + unused derive).
2. **dedupe** — clone 1 / clone 3 if judged clearer; else record "evaluated, kept" here.
3. **simplify** — only spots passing the simplify gate; may legitimately be empty.

## Batch outcomes

- **Batch 1 — visibility (`7bcf567`)**: deleted `CliTranscriber::store()`; demoted
  9 items to `pub(crate)`; removed unused `FakeMediaPreparer` Default derive.
  First gate FAILED on `ModelStore::check_ready` demotion (`tests/download_e2e.rs`
  is a separate crate and uses it) → that one demotion reverted, item whitelisted.
  Clippy then flagged 3 test-only helpers as dead in prod → `#[cfg(test)]`-gated
  (`is_supported_code`, `is_model_complete`, `with_root_and_exe_dir`).
  Tests byte-unmodified throughout; 63 green.
- **Batch 2 — dedupe (`24d9272`)**: clone 3 fixed via shared
  `ProcessOutput::ensure_success` in `childproc.rs` (CLI + ffmpeg exits).
  Clone 1 (render SRT/VTT loops) evaluated and KEPT — two short format-specific
  loops beat a boolean-flagged shared fn. Clone 2 whitelisted (mock fake).
- **Batch 3 — simplify**: evaluated, NO changes. No `allow(dead_code)`/`todo!`
  anywhere; longest fns are coherent linear cores (`update` 395 — just
  restructured+screened in Spec 3; `run_process` 146; `ensure_binary` 134).
  Nothing passed the behaviour-exact + strictly-clearer bar.
- **Fresh review**: subagent quota-failed (disclosed); fallback self-review +
  `git diff 87bbb9e..HEAD` verification — zero `tests/` or Cargo changes.
