# Plan 10 — Arabic Fonts and Shaping

1. Copy font TTFs into `assets/fonts/`; fetch/write OFL license note (`assets/fonts/README.md`).
2. Add deps `rustybuzz` + `ttf-parser` (ttf-parser already transitive in lockfile at 0.25).
3. `src/textshape.rs`: reverse-cmap (OnceLock) + `shape_for_display` (Arabic-run detection, rustybuzz RTL shaping, presentation-form mapping, cluster fallback); unit tests.
4. `src/app.rs`: `build_font_definitions()` (embed fonts, families); `apply_theme` uses Readex Bold/Medium named families for heading/button; apply `shape_for_display` to result-card and live-panel transcript labels; font-registration test.
5. Headless screenshot with Arabic mock transcript (temporary seed patch, reverted after capture); save evidence PNG to `codev/resources/`.
6. fmt/clippy/test/shear, review doc, commit; rebuild release.
