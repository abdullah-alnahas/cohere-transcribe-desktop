# Plan 13 — i18n EN/AR/TR + RTL

1. Inventory every user-facing literal in the gpui view (from the
   ported app.rs); build `src/i18n.rs` `Strings` struct + EN table.
2. Author AR and TR tables (proper translations; Turkish literals as-is).
3. Wire selector in Options + `COHERE_TRANSCRIBE_UI_LANG` startup
   override; view renders all copy from the selected table.
4. RTL: `dir` flag flips row order/alignment in header, Option rows,
   action rows, progress row, result buttons; verify no clipped text.
5. Tests: table completeness, dir mapping, env parsing.
6. Gate (nightly cargo), release build, Xvfb click-through in ar+tr
   (mock Arabic transcript), screenshots, review 13, commit.
