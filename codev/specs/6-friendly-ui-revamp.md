# Spec 6 — Friendly UI/UX Revamp (framework-driven)

> SPIR iteration 6. User request (2026-12-10): "do a new codev SPIR iteration for ui/ux revamping.
> the ui/ux is really bad!! use /impeccable, emil, @ux-audit-framework-v2.md, and better-*
> (e.g. interface) for a complete redesign of the UI/UX into an extremely friendly ui/ux."
> Builds on Spec 3 (warm light world + 3-step layout); this iteration replaces the layout
> structure, not the visual world.

## Audit (adapted from ux-audit-framework-v2 to a native egui desktop app)

Web-only checks (DOM landmarks, Playwright, axe) are replaced by egui-equivalent evidence:
screenshots at 780x700 and 520 min width, source inspection, and the unit/contrast tests.
Keyboard-walk rules are `BLOCKED-TEST` in this headless environment (no WM → no synthetic input;
Spec 5 F3), not failed.

| Rule | Verdict | Evidence |
|---|---|---|
| USA-01 dominant action | PASS | one primary CTA (Transcribe) per view |
| ONB-01 progressive disclosure | **FAIL (Major)** | every setting visible on first screen; 6+ controls before any file is chosen |
| VIS-01 hierarchy | **FAIL (Major)** | heading 22 vs body 15 vs step titles 16; muted prose everywhere; weak focal point |
| VIS-02 typography | **FAIL (Minor)** | body 15px < 16px |
| FRM-02 visible labels | **FAIL (Major)** | path field has placeholder only (label line was removed in Spec 3 compaction) |
| FBK-03 completion | **FAIL (Minor)** | result appears without an explicit success state |
| A11Y-03 contrast | PASS | unit-tested ≥4.5:1 in apply_theme |
| A11Y-10 target size | PASS | interact height 30 ≥ 24 |
| A11Y-04/05 keyboard/focus | BLOCKED-TEST | headless display cannot deliver synthetic input; platform focus visuals kept |
| RES-01 fluid | PASS | 520px min width verified by screenshot in Spec 3 |
| STA-01/02 loading/empty | PASS | spinner + stage text; empty transcript area explained |
| FBK-01 progress | PASS | stage text + spinner + cancel; transcription duration is not measurable |
| MIC-01 motion | PASS | busy-only motion (spinner) |
| THM-01 tokens | PASS | palette constants + apply_theme |
| CNT-01/03 copy | PASS | sentence case, verb-first (kept from Spec 3) |
| I18N-01 | N-A | single locale by design; whole-sentence strings kept |

## Baked decisions

- **Hero-first layout.** The first card is a big drop target: "Drop a video or audio file here",
  or the chosen file shown by name (18px) + full path (muted, small) + "Change…" button.
  The typed-path field stays (single source of truth) with a persistent visible label.
- **Progressive disclosure.** Model / Language / Transcript style / word timestamps / model cost
  move into a collapsed "Options" disclosure (default closed). Defaults already fit most users.
- **Two-step mental model:** "1 · Choose a file" then "2 · Transcribe to text"; Options sits
  between them as an aside, not a numbered step.
- **One primary action:** a full-width 44px amber "Transcribe to text" button. While running or
  downloading it is replaced by the same row (spinner + stage + Cancel), so the layout doesn't jump.
- **Readiness as a compact status line**, not a wall: muted "Ready." when fine; the existing
  error + download/repair button only when not.
- **Explicit completion:** the result card is titled "Your transcript is ready" with Copy and the
  Save trio (existing overwrite-confirmation logic untouched).
- **Type scale:** Heading 26, Body 16, Small 13 (bundled font only; no new dependency).
- unchanged: all logic methods, worker protocol, save/confirm logic, palette, contrast tests,
  and the existing unit tests (view-only iteration, like Spec 3).

## Acceptance criteria

- [ ] AC1: Type scale updated (Heading 26, Body 16, Small 13); contrast tests still pass.
- [ ] AC2: Hero drop card with the two states (empty prompt / chosen file name+path+Change) and a persistently labelled path field.
- [ ] AC3: Options (model, language, style, word timestamps, cost) live in a collapsed disclosure; default closed; all behaviors preserved (model change refreshes readiness, word-ts gated by capabilities).
- [ ] AC4: Exactly one primary CTA ("Transcribe to text", 44px, amber when enabled); running/downloading states replace it in place with stage + Cancel; readiness line compact.
- [ ] AC5: Result card titled "Your transcript is ready"; Copy + Save trio keep their confirm-overwrite behavior.
- [ ] AC6: No layout clipping at 780x700 or 520 min width (screenshots inspected); 65 tests, clippy `-D warnings`, fmt green; release build ok.
- [ ] AC7: SPIR review written, ACs ticked, arch/lessons routing updated.

## Non-goals

Dark theme, custom fonts, animation framework, queue UI, transcript editing, settings persistence.
