# Lessons Learned

## Spec 1 case notes
- Upstream `transcribe` v2.0.0 zip unpacks to a single top dir with `$ORIGIN/libtorch/lib` RUNPATH — flattening into cache `bin/` works from any cwd, no `LD_LIBRARY_PATH`. Probe proved this before any code depended on it.
- Upstream CLI decodes audio only: ffmpeg extraction is mandatory for video in every backend variant considered.
- `sha2` 0.11 `finalize()` needs manual hex encoding (no `format!("{:x}")` on the digest in this version's usage here).
- eframe pinned 0.29 / rfd 0.18 xdg-portal-only: compiles with no GTK dev libs on this machine; deliberate pin, revisit at next GUI work.
- ETXTBSY (os error 26) when spawning a just-written stub executable: bounded retry (40×25ms) in `childproc::run_process` fixed a flaky stub test and also covers freshly-extracted downloads.

## Consultation mechanics
- 5-lane consultation (Codex CLI, DeepSeek/GLM/Kimi/Gemini subagents) reached unanimous verdict on backend choice; convergent concerns (MediaPreparer seam, indeterminate progress, probe-first, drain threads, preflight) were adopted into the spec unchanged.
- agy (Antigravity) died on quota 429 mid-consultation: substituted a Gemini subagent and disclosed it in spec/plan/review. Never claim a lane consulted when it failed.
- Local `codex` v0.142.5 couldn't run the configured model; `npx -y @openai/codex@latest exec --sandbox read-only --skip-git-repo-check -o <file> -` with stdin prompt worked. Verify CLI/model compat first.
- codev `afx`/Agent Farm was NOT used; SPIR documents were followed with the architect building directly in OpenCode — `.codev/config.json` still holds claude defaults (known deviation, harmless locally).

## GUI verification gaps
- This compositor lacks wlr-screencopy (`grim` fails): no screenshot evidence exists for Spec 1. Evidence used = launch-smoke timeouts (mock + release) + pipeline tests. Future GUI specs should budget an xvfb/screenshot-capable smoke.
- Transcript pane is display-only (TextEdit over clone); save uses backend transcript. Noted as debt, not a silent feature.
