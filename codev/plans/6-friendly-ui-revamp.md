# Plan 6 — Friendly UI/UX Revamp

```json
[
  {"phase": 1, "name": "type-and-status", "status": "completed"},
  {"phase": 2, "name": "hero-layout", "status": "completed"},
  {"phase": 3, "name": "verify-review", "status": "completed"}
]
```

## Phase 1 — Type scale and status line

`src/app.rs` `apply_theme`: Heading 26, Body 16, Small 13. Keep contrast assertions.
Step 3 readiness block becomes a compact line ("Ready." muted / spinner / error + repair).

Gate: `cargo test`, screenshot at 780x700.

## Phase 2 — Hero layout

Rewrite the `update()` view (view only; logic methods untouched):
- "1 · Choose a file" hero card: empty prompt ("Drop a video or audio file here" + "Choose a file…")
  or chosen file (name 18px, path small muted, "Change…" right-aligned).
- Persistent small label above the path field ("Or type or paste a path:").
- "Options" CollapsingHeader (default closed) containing the existing model/language/style/
  word-timestamp controls and the cost line.
- "2 · Transcribe to text" card: readiness line, banners (error wins), then one full-width 44px
  primary button; running/downloading rows replace it in place with spinner + stage + Cancel.
- Result card titled "Your transcript is ready".

Gate: `cargo test` (65), fmt, clippy; screenshots at 780x700 and 520 width inspected.

## Phase 3 — Verify and review

Release build, final screenshot, tick ACs, write `codev/reviews/6-friendly-ui-revamp.md`,
route lessons to HOT files if novel, commit and summarize.
