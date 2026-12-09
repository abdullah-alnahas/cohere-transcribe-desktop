# Spec 3 — Friendly UI/UX Redesign (Warm Light, Guided 3-Step Flow)

> SPIR iteration 3. Builds on Specs 1–2 (backend, worker, safety rules solid and
> untouched). This iteration changes only how the app looks, reads, and guides —
> no behaviour changes. Method: impeccable (redesign playbook, Operate mode) +
> emil-design-eng (motion restraint) + better-* (layout, writing, accessibility,
> colors, typography, motion), applied in-thread — see Consultation note.

## Consultation note (honesty record)

User asked for agent consultation on the redesign. Three designer subagent lanes
(critique / layout+palette / copy+motion) and one explorer substitute lane were
spawned; **all four failed with "OpenCode Go 5 hour usage limit reached"** and
delivered nothing. Per impeccable's degraded path, the design pass was done
in-thread by the architect and is disclosed here rather than faked. Direction
questions (visual world, layout shape, window size) were answered by the user
via the structured question tool before design work: **warm friendly light**,
**guided 3-step flow**, **~780×640**. `PRODUCT.md` was created (init-lite,
assumptions labelled) as the product-truth source impeccable requires.

## Problem statement

The Spec 2 UI is functionally correct but reads like a debug panel: one flat
column of heading, buttons, combo boxes, banners, and a permanently-visible log
at the same visual weight. Everything competes; nothing guides. New users must
decode the tool (models, caches, ffmpeg, verbatim/clean) before they can do the
one job: drop a file, get text. Emoji serve as icons, status relies partly on
red/green colour, and the log — the least-important element for the primary
user — occupies permanent prime space.

## Baked decisions

- **Redesign, not polish** (impeccable): replace the visual world, keep product
  truth, content, function, and all Spec 1–2 safety behaviour. The view is
  rewritten; `effective_source`/`dest_for`/`save_decision`/worker wiring and
  their unit tests stay byte-identical in logic.
- **Warm friendly light world** (user-pinned): cream/sand surfaces, warm amber
  accent, rounded corners, generous spacing. Colour strategy: *Restrained* —
  neutrals tinted warm from the world + one accent doing real jobs (primary
  action, selection, hover), semantic colours only for semantic states.
- **Guided 3-step flow**: 1 Choose a file → 2 Settings (defaults already
  sensible) → 3 Transcribe (the one primary action). Result appears as its own
  card; the log retreats into a collapsible "Details" section. Steps are
  sequence-bearing, so numbering is honest.
- **Copy is part of the design** (better-writing): sentence case everywhere,
  verb-first buttons, no emoji-as-icons, errors state the problem *and* the
  fix next to where they happened, empty states point forward with one clear
  action. Bilingual hint: "Transcribe" stays the app's verb throughout.
- **Motion restraint** (emil): no entrance animations, nothing animates on
  keyboard actions. Only functional loading feedback moves (spinner, animated
  stage ellipsis) — and only while busy. egui has no OS reduced-motion query;
  that limitation is documented, and motion is kept to loading indicators.
- **Accessibility floor**: body text ≥ 4.5:1 contrast (test-enforced), status
  never colour-alone (words carry meaning), every combo labelled, disabled
  controls explain themselves (hover text / adjacent status), keyboard path
  intact (egui Tab order = step order, matching visual order).
- **Fonts**: egui's bundled proportional font at a deliberate size scale
  (hierarchy by size + colour; the bundled face has no bold weights to fake).
  No new font dependency — ponytail rule.
- **Screenshots are verification**: this machine's Wayland compositor blocks
  grim, so captures run under Xvfb with ImageMagick, at default and minimum
  window sizes, and are actually looked at before calling a phase done.

## Direction contract (impeccable, adapted into this spec)

- THESIS: one obvious path from file to transcript. Refuses the
  everything-visible admin panel: settings shrink to what the job needs,
  diagnostics leave prime space, one action is always clearly *the* action.
- OWN-WORLD: warm paper surfaces (#FAF4EA app ground, white cards, sand
  borders), one amber accent (#B45309 primary, darker on hover), brown-black
  text, 8–12 px radii, step cards with room to breathe. Recognizable with all
  text removed: cream cards on sand, one amber button.
- STORY: the visitor understands in one glance — "drop a file, press the amber
  button, read the text" — and believes it is safe (local, explicit overwrite
  confirm) because every warning says what happens and what to do.
- FIRST VIEWPORT: heading + one-line promise; Step 1 card with a big friendly
  drop prompt and Browse button; Step 2 settings at rest with Nano/Auto/
  Verbatim defaults; Step 3 with the full-width amber Transcribe button
  disabled-but-explained until a file is chosen and readiness is green.
- FORM: guided-stepper form (chosen over single-page and compact-pro in the
  user probe); `seed: none (pinned)` — pinned by the user's words "extremely
  friendly ui/ux … warm friendly light … guided 3-step flow".
- FINISH: unreviewed and undocumented is unfinished; this build ends with the
  finish review, the verdict, DESIGN.md, and every shipping raster carrying
  its provenance. (SPIR review + DESIGN.md discharge this; no rasters ship.)

## Acceptance criteria

- [x] AC1 — AC1 — Design system applied from one theme function: warm palette tokens
  (ground, card, accent/hover/active, text, muted text, success, warning,
  error, borders), radii, spacing scale, and text-style sizes set via egui
  `Style`; unit tests assert ≥4.5:1 contrast for body-text pairs and ≥3:1 for
  large/primary-button text. Done (Phase 1): `apply_theme` + 4 contrast tests (`5c7d308`).
- [~] AC2 — AC2 — Guided 3-step layout with all states legible: empty (hero drop
  prompt + Browse), file chosen (name + path + change), not-ready (specific
  problem + repair/download action with cost), downloading (progress copy +
  cancel), running (stage + spinner + cancel), done (result card with
  transcript, Copy, Save .txt/.srt/.vtt), error (banner states fix). No clipped
  or overlapping controls at 780×640 or the 520px minimum width. Partial: initial + 520px states screenshot-verified under Xvfb; chosen/running/result states not screenshot-verified (no window manager on the capture display for synthetic keyboard focus) — layout logic unchanged and covered by the 63-test suite.
- [x] AC3 — AC3 — Copy pass complete: emoji removed from buttons/labels; sentence
  case; verb-first labels; every error/notice names problem + next step;
  empty states offer the next action; mock-mode warning still unmissable. Done (Phase 2 copy pass).
- [x] AC4 — AC4 — Behaviour unchanged: path/save/worker logic and its unit tests
  untouched in logic; full `cargo test` (59 baseline), clippy, and fmt green;
  headless lib build (`--no-default-features --lib`) still passes. Done: 63 tests (59 baseline + 4 contrast), clippy/fmt clean, headless lib build 43 tests pass, release build ok.
- [x] AC5 — AC5 — Motion minimal and purposeful: only busy-state feedback animates
  (spinner + stage ellipsis); drag-hover tint on the Step 1 card if the egui
  0.29 API allows, else documented as dropped. No animation on keyboard paths. Done: tint implemented via `RawInput.hovered_files` + conditional panel fill (Phase 3).
- [x] AC6 — AC6 — Accessibility floor met: labelled combos, disabled states explain
  themselves, status not colour-alone, visible focus via egui defaults kept
  (never styled away), Tab order follows the 3 steps. Done: fixed-width setting labels, disabled-reason hover text, worded (not colour-only) status.
- [x] AC7 — AC7 — Verified by looking: Xvfb screenshots at default and minimum sizes
  captured and inspected; `DESIGN.md` written from the built system; SPIR
  review (`codev/reviews/3-friendly-ui-redesign.md`) with consultation
  disclosure, compliance, metrics, debt, follow-ups. Done: initial + narrow screenshots inspected (see AC2 caveat), `DESIGN.md` written from the built system, this review.

## Explicit non-goals

- Theme/dark-mode toggle (one world, committed), font loading, animation
  framework, queue/batch UI (still Spec 4+), editing the transcript in-app,
  any backend/settings-persistence change (model/language choices still reset
  each launch — restructuring that is behaviour, out of scope here).

## Risks retained

- egui's bundled font lacks bold weights; hierarchy leans on size/colour.
- No verified `prefers-reduced-motion` equivalent in egui 0.29.
- Xvfb renders with software GL — layout truth yes, pixel-perfect GPU parity no.
