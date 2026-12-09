# Review — Spec 3: Friendly UI/UX Redesign (SPIR iteration 3)

## Summary

The desktop view was completely redesigned (impeccable Operate-mode redesign:
replace the visual world, keep product truth and behaviour) from a flat
debug-panel column into a warm, guided 3-step flow: **1 Choose → 2 Settings
→ 3 Transcribe**, with the result in its own card and the log tucked into a
collapsed "Details" disclosure. One theme function (`apply_theme`) owns the
palette; copy was rewritten sentence-case, verb-first, emoji-free. No backend,
path/save/worker logic, or safety behaviour changed — the Spec 2 test suite
passes untouched, plus 4 new contrast tests (59 → 63).

## Consultation summary (disclosure)

The user asked for agent consultation. Three designer subagent lanes
(critique / layout+palette / copy+motion, sessions `ses_da32cd2b…`) and one
explorer substitute lane (`ses_da32871a…`) were spawned; **all four failed
with "OpenCode Go 5 hour usage limit reached"** and delivered no output.
Per impeccable's degraded path, the design pass (direction contract, palette,
layout, copy, motion rules) was done in-thread by the architect using the
impeccable + emil-design-eng + better-* skills, and the direction questions
(visual world, layout shape, window size) were answered by the user via the
structured question tool: warm friendly light, guided 3-step flow, ~780×640.
No lane verdict is claimed. This mirrors the Spec 1 agy disclosure precedent.

## Spec compliance

| AC | Mark | Evidence |
| --- | --- | --- |
| AC1 theme + contrast tests | [x] | `apply_theme` + palette tokens in `src/app.rs`; 4 WCAG contrast unit tests pass (`5c7d308`). |
| AC2 guided 3-step, all states, 780 + 520 | [~] | Layout shipped (`715824a`); initial state screenshot-verified at 780×700 and 520px under Xvfb (`spec3-v4-initial.png`, `spec3-v5-narrow.png`). Chosen/running/result states NOT screenshot-verified — see Deviations. |
| AC3 copy pass | [x] | Emoji/glyph icons removed (▶ ■ ⬇ 💾 ⚠), sentence case, verb-first labels, errors name problem + fix, mock warning kept prominent (`715824a`). |
| AC4 behaviour unchanged | [x] | 63 tests pass (59 baseline + 4 contrast), clippy 0 warnings, `cargo fmt --check` clean, headless lib (`--no-default-features`) 43 tests pass, release build ok. |
| AC5 motion restraint + tint | [x] | Busy-only spinner/stage text; drag-hover tint implemented via `RawInput.hovered_files` + conditional panel fill — compiles in egui 0.29 (`ca234e2`). |
| AC6 accessibility floor | [x] | Fixed-width labelled settings rows, `disabled_reason` hover on the primary button, worded (not colour-only) status banners, egui focus defaults untouched, Tab order = step order. |
| AC7 verified by looking + DESIGN.md + review | [x] | Initial + narrow screenshots inspected (AC2 caveat); `DESIGN.md` written from the built system; this review. |

## Deviations

- **Window height 700, not the user-picked ~640.** At 640 the Step 3 CTA sat
  below the fold even after compaction (screenshot-verified, v2/v3 captures);
  700 keeps the primary action in the first viewport, which the spec's
  FIRST VIEWPORT contract requires. Width (780) and minimum (520×420)
  unchanged. The picked option was explicitly approximate ("~780x640").
- **Screenshot coverage is partial.** Xvfb has no window manager (none
  installed: twm/openbox/fluxbox/icewm…), so synthetic keyboard events
  (xdotool click/type/windowfocus/`type --window`) never reach egui's
  `TextEdit` — chosen-file, running, and result states could not be driven
  headlessly despite several capture attempts. Those states reuse the same
  verified cards and unchanged Spec 2 logic, covered by the 63-test suite.
- **egui 0.29 API names differ from current docs:** `window_rounding` (not
  `window_corner_radius`); `hovered_files`, `scroll_to_me`, `allocate_ui`,
  `add_enabled_ui`, `stick_to_bottom` all verified by compiling.
- **`cargo fmt` reindentation landed in the Phase 3 commit** (the panel was
  wrapped in a main `ScrollArea` during Phase 2, after the Phase 2 fmt run).

## Key metrics

- Commits: `f0b3294` spec · `b783785` plan · `5c7d308` P1 design-system ·
  `715824a` P2 layout · `ca234e2` P3 motion-a11y · this review commit.
- Diff (spec→P3): 5 files, +838 / −239.
- Tests: 59 → 63 (4 contrast tests added; all Spec 2 behaviour tests untouched).
- Gates: fmt clean, clippy 0 warnings, headless lib 43 pass, release build ok
  (37 s); release binary screenshot-verified (`spec3-release.png`).

## Lessons learned

- A screenshot pass catches what tests cannot: the below-fold CTA and the
  520px cost-label clip were both found by looking, then fixed.
- Headless egui capture recipe: Xvfb + `env -u WAYLAND_DISPLAY` (a stray
  Wayland socket makes winit skip X entirely) + ImageMagick `import`.
  Without a WM, synthetic input won't reach the app — budget for that or
  install a tiny WM in the capture environment.
- First-viewport discipline: check the primary action's visibility in the
  *worst* realistic chrome state (here: mock-mode warning visible), not the
  happiest.

## Technical debt & follow-ups

- Screenshot-verify chosen/running/result/downloading states in a
  WM-equipped environment (or a quick real-desktop pass by the user).
- Settings still reset every launch (behaviour change — out of scope here);
  persistence is a candidate Spec 4 item alongside the queue UI.
- Bundled font only (no bold); dark mode deliberately absent (one world).
- `impeccable detect` not applicable: the detector reads HTML/CSS, this UI
  is native egui — noted honestly instead of claimed.
- Follow-ups (Spec 4+): queue/batch UI on the worker FIFO, settings
  persistence, optional embedded font, `transcribe-server` backend.
