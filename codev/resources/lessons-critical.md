# lessons-critical.md — Always-On Engineering Wisdom (HOT tier)

<!-- HOT tier: capped lessons + a bounded map of lessons-learned.md. CAP: <=10 lessons, <=12 map topics, <=35 lines. -->

## Critical lessons (consult before deciding)
- Probe the real upstream binary BEFORE writing GUI/pipeline code — layout, rpath, stdout/stderr contract, exit codes (Spec 1 Phase 1 pattern).
- "It compiled" / "tests pass" is not "it works" — verify the real user path (real binary, fresh cache, actual download) before calling it done. For egui screenshots: Xvfb with `WAYLAND_DISPLAY` unset (else winit picks Wayland and no window appears); without a window manager, synthetic keyboard events never reach the app, so interactive states can't be driven headlessly.
- Stub executables (shell scripts recording argv) test child-process code fast with zero model weights.
- Drain stdout and stderr on separate threads; a full pipe deadlocks a waited-on child.
- Spawning a just-written executable can fail ETXTBSY (26): bounded spawn retry in `childproc` — keep it.
- Cancel must kill AND reap the child and clean its tempdir; test with a `sleep` stub. Keep ratchet gates mechanical (`.githooks/pre-commit`: fmt/clippy -D/shear/tests); a failed cleanup batch reverts — never edit tests to pass.
- Multi-model consultation works best on ONE irreversible decision, up-front; disclose failed lanes (agy quota), never fake a verdict. Lane quota failures recur (Specs 3+4) — disclose and fall back to verified self-review.
- Check CLI/model compatibility (codex version) before a long consultation, not during it.
- Probe upstream OUTPUT FORMAT for every flag before writing its parser (`--word-timestamps`: text lines then `start end word` lines) and fixture-test the parser against the captured bytes.
- A long-lived worker must catch backend panics at the job boundary (`catch_unwind` → `Completed(Err)`) and the UI must treat channel disconnect as Idle+error — never wedge in "Running". Test with a panicking fake backend.

## Map of lessons-learned.md (consult when…)
- Spec 1 case notes — recalling why the seam/pin/retry exist.
- Consultation mechanics — running agy/codex/subagent lanes again.
- GUI verification gaps — planning screenshot-capable smoke tests.
