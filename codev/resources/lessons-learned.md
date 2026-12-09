# Lessons Learned

## Spec 1 case notes
- Upstream `transcribe` v2.0.0 zip unpacks to a single top dir with `$ORIGIN/libtorch/lib` RUNPATH — flattening into cache `bin/` works from any cwd, no `LD_LIBRARY_PATH`. Probe proved this before any code depended on it.
- Upstream CLI decodes audio only: ffmpeg extraction is mandatory for video in every backend variant considered.
- `sha2` 0.11 `finalize()` needs manual hex encoding (no `format!("{:x}")` on the digest in this version's usage here).
- eframe pinned 0.29 / rfd 0.18 xdg-portal-only: compiles with no GTK dev libs on this machine; deliberate pin, revisit at next GUI work.
- ETXTBSY (os error 26) when spawning a just-written stub executable: bounded retry (40×25ms) in `childproc::run_process` fixed a flaky stub test and also covers freshly-extracted downloads.

## Spec 2 case notes
- `--word-timestamps` output probed before parsing: transcript text block first, then one `start end word` line per word (float seconds). Parser fixture-tested against captured bytes, incl. multi-word lines and multiline text.
- Upstream v2.0.0 release assets (via GitHub API digests): linux-x86_64, linux-aarch64, macos-aarch64 only — NO Windows/Intel-Mac binary. Check published assets before promising any platform; our code is ready, upstream blocks.
- HF pinning: revision-pinned `resolve/<rev>` URLs; small files carry no LFS SHA in the API → pin exact size; `model.safetensors` has a SHA-256 → pin both. Exact-size sparse test files via `set_len(spec.size)` exercise completeness without gigabytes of disk.
- Clippy `result_unit_err`: `Result<_, ()>` for drain outcomes → dedicated `WorkerDrain::{Events, Disconnected}` enum (partial events preserved on disconnect) — clearer and lint-clean. Same instinct: `probe_ok -> bool` for timed `--help`/`--version` probes.
- Worker panic survival: `catch_unwind(AssertUnwindSafe(..))` around each job/readiness in `runner.rs`; a `PanicTranscriber` test proves the worker reports `Completed(Err(Io))` and still answers the next command. Channel-disconnect in the GUI degrades to Idle+error instead of wedging.
- `cargo fmt` gate: Spec 1 shipped unformatted code and review-0002 caught it via `cargo fmt --check` failing. Run `cargo fmt` every phase; treat fmt+clippy as done-gates from phase 1 of any spec.
- eframe 0.29 verified APIs used in Spec 2: `ui.add_enabled_ui`, `add_enabled` on TextEdit, `ScrollArea::stick_to_bottom`, `ui.spinner()`, `ctx.copy_text`, `App::on_exit(&mut self, Option<&glow::Context>)` — all compile as-is; check docs before inventing variants.

## Consultation mechanics
- 5-lane consultation (Codex CLI, DeepSeek/GLM/Kimi/Gemini subagents) reached unanimous verdict on backend choice; convergent concerns (MediaPreparer seam, indeterminate progress, probe-first, drain threads, preflight) were adopted into the spec unchanged.
- agy (Antigravity) died on quota 429 mid-consultation: substituted a Gemini subagent and disclosed it in spec/plan/review. Never claim a lane consulted when it failed.
- Local `codex` v0.142.5 couldn't run the configured model; `npx -y @openai/codex@latest exec --sandbox read-only --skip-git-repo-check -o <file> -` with stdin prompt worked. Verify CLI/model compat first.
- codev `afx`/Agent Farm was NOT used; SPIR documents were followed with the architect building directly in OpenCode — `.codev/config.json` still holds claude defaults (known deviation, harmless locally).

## GUI verification gaps
- This compositor lacks wlr-screencopy (`grim` fails): no screenshot evidence exists for Spec 1. Evidence used = launch-smoke timeouts (mock + release) + pipeline tests. Future GUI specs should budget an xvfb/screenshot-capable smoke.
- Spec 1 transcript pane was display-only (TextEdit over clone that looked editable); Spec 2 replaced it with an honestly read-only selectable label + Copy button, and save is bound to the completed job's source. The debt is closed; the launch-smoke (no screenshot) gap remains.
