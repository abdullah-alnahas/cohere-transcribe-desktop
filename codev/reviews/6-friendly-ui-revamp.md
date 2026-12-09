# Review 6 — Friendly UI/UX Revamp

## Summary

Framework-driven UI revamp (ux-audit-framework-v2 adapted to a native egui desktop app).
The screen is now hero-first: a big drop target, the chosen file by name, options folded away
behind disclosure, a compact readiness line and exactly one 44px primary action, with an
explicit result state. View-only iteration: all logic methods, the worker protocol, save/confirm
logic and unit tests are untouched.

## Spec compliance

- [x] AC1: Type scale updated in `apply_theme` (Heading 26, Body 16, Small 13); contrast tests pass.
- [x] AC2: Hero card has both states (drop prompt / file name + path + Change…) and the path field has a persistent label.
- [x] AC3: Options disclosure (collapsed by default) holds model, language, style, word timestamps and cost; model change still refreshes readiness; word-timestamp gating by capabilities preserved.
- [x] AC4: One primary CTA ("Transcribe to text", 44px, amber when enabled); running/downloading replace it in place with spinner + stage + Cancel; readiness is a compact line.
- [x] AC5: Result card titled "Your transcript is ready"; Copy + Save trio keep the overwrite-confirmation behavior.
- [x] AC6: No clipping at 780x700 or 520px (screenshots inspected: `s6-ui-1.png`, `s6-ui-2-narrow.png`); 65 tests, clippy `-D warnings`, fmt green; release build ok.
- [x] AC7: This review; arch/lessons routing below.

## Audit notes (framework-adapted)

Web-only rules (DOM landmarks, Playwright, axe) are N-A for a native egui app; keyboard-walk
rules stay BLOCKED-TEST in this headless environment (no WM → no synthetic input, Spec 5 F3).
Fixed from the audit: ONB-01 (progressive disclosure), VIS-01 (hierarchy), VIS-02 (body ≥16),
FRM-02 (persistent field label), FBK-03 (explicit completion). PASS retained: USA-01, A11Y-03,
A11Y-10, RES-01, STA-01/02, FBK-01, MIC-01, THM-01, CNT-01/03.

## Deviations

- Window kept at 780x700 (Spec 3 decision); the redesigned screen fits without scrolling at that size.
- Interactive states were verified by screenshots of the initial and narrow layouts only; the
  headless display cannot drive keyboard/mouse input into egui.

## Metrics

- Commits: `c966dae` (spec+plan), `10ffdd9` (phases 1-2), plus this review commit.
- Diff: src/app.rs +175/-148; tests unchanged (65 passing).
- Files touched: src/app.rs, plan, spec, review.

## Lessons

- The biggest perceived-quality jump came from removing controls (disclosure) and enlarging
  type, not from adding decoration.
- Two-step narrative ("Choose" → "Transcribe") matches the real task better than a forced 3-step.

## Technical debt / follow-ups

- Dark theme, settings persistence and queue UI remain future specs.
- Screenshot-based verification only; a desktop session would allow real interaction checks.
