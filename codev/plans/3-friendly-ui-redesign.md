# Plan 3 — Friendly UI/UX Redesign

Spec: `codev/specs/3-friendly-ui-redesign.md` · Consultation: 0/4 subagent lanes
delivered (OpenCode Go quota); in-thread design pass substituted and disclosed
in the spec. Direction pinned by user answers: warm friendly light, guided
3-step flow, ~780×640.

## Phase 1 — design-system: theme tokens, spacing, type, friendly copy constants

- Add `apply_theme(&egui::Context)` in `src/app.rs` (called from the eframe
  creator closure in `main.rs` via `CreationContext::egui_ctx`):
  warm `Visuals` (ground #FAF4EA, card white, amber accent #B45309 / hover
  #92400E, text #292018, muted #6F5F4C, success/warning/error semantic pairs,
  sand borders), widget corner radius 8, `text_styles` sizes (Heading 24,
  Body/Button 15, Small 12.5, Mono 13), spacing (item_spacing 10×8,
  button_padding 12×7, interact_size, window margin).
- Palette constants as `const` hex→`Color32` helpers so tests can assert
  contrast: body text on ground/card ≥4.5:1, muted on ground ≥4.5:1, white on
  accent ≥4.5:1 (large-text ≥3:1 floor), error text on its tint ≥4.5:1.
- New copy constants where strings are shared (stage labels get friendly
  sentences; button labels verb-first, emoji-free).
- Verify: `cargo test` (contrast tests), clippy, fmt. Screenshot smoke (Xvfb)
  to confirm theme applies and nothing became unreadable.

## Phase 2 — layout: guided 3-step flow, hero empty state, result card, collapsible log

- Rewrite `update()` view (logic methods untouched):
  header (title + one-line promise + mock warning slot) → Step 1 card
  (empty: centered drop prompt + Browse; chosen: file name, muted path,
  Change button, path field retained below) → Step 2 card (labelled rows:
  Model+cost, Language, Mode, Word timestamps with hint) → readiness status
  line → Step 3 card (full-width primary Transcribe; running state swaps to
  spinner+stage+Cancel; downloading shows progress copy + Cancel download;
  not-ready shows problem + Download/repair button) → banner slot (error wins,
  friendly framed strips, not bare coloured text) → result card when done
  (transcript heading + source name, selectable text scroll area, Copy +
  Save .txt/.srt/.vtt with existing overwrite-confirm relabel) →
  `CollapsingHeader` "Details" holding the stick-to-bottom log, closed by
  default.
- All disable rules preserved (busy disables steps 1–2 inputs; Transcribe
  gating unchanged). Drag&drop still fills the path field.
- Verify: tests green (logic fns untouched), Xvfb screenshots at 780×640 and
  520px min width in empty/chosen/running(done via mock)/error states,
  inspected for overlap/clipping; fix batch before re-shooting.

## Phase 3 — motion + accessibility polish

- Busy feedback only: existing spinner + animated ellipsis on the stage label
  (time-based, driven by the existing 100 ms repaint while busy).
- Drag-hover tint on Step 1 card via `ctx.input` hovered-files if egui 0.29
  exposes it (compile-gated; dropped + documented if not).
- Accessibility pass: combo labels, hover explanations on disabled controls
  (Transcribe disabled reason as hover/status text), status words never
  colour-alone, focus rings untouched, Tab order = step order.
- Verify: screenshot states re-checked (running state via mock mode), tests.

## Phase 4 — verify, DESIGN.md, SPIR review

- Full gates: `cargo fmt --check`, clippy `--all-targets`, `cargo test`,
  `--no-default-features --lib`, release build, Xvfb launch smoke (mock mode,
  stays-open check + screenshot).
- Write `DESIGN.md` from the built system (tokens, rules, anti-patterns).
- Spec AC checkboxes updated with evidence; SPIR review:
  `codev/reviews/3-friendly-ui-redesign.md` (compliance, deviations incl.
  consultation substitution + font/motion limitations, metrics, debt,
  follow-ups); arch/lessons routing updated.

## Machine-readable status

```json
[
  {"phase": 1, "name": "design-system", "status": "completed"},
  {"phase": 2, "name": "layout", "status": "completed"},
  {"phase": 3, "name": "motion-a11y", "status": "completed"},
  {"phase": 4, "name": "verify-review", "status": "completed"}
]
```
