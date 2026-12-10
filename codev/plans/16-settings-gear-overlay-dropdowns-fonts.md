# Plan 16

1. Specs 16 committed (this plan + spec).
2. Fonts: copy Inter-{Regular,Medium,SemiBold,Bold}.ttf +
   NotoSansArabic-{Regular,Medium,Bold}.ttf into assets/fonts/ (+ OFL
   texts); main.rs FONT_FILES swap; font family/weight wiring in app.rs
   (base "Inter", fallbacks ["Noto Sans Arabic"]); delete ReadexPro-*.ttf
   from assets/fonts/ (keep Plex for textshape lib). Update
   assets/fonts/README.md if present.
3. Gear SVG: small settings-gear path SVG (24x24, currentColor via
   text_color) embedded in app.rs or assets/icon/gear.svg +
   include_bytes. Titlebar: gear button before window-buttons cluster;
   settings_open state; popover via deferred(anchored().attach(...)).
   Bounds capture: on_children_prepainted on gear wrapper and each
   dropdown toggle wrapper → Rc<Cell<Bounds<Pixels>>> fields.
4. app.rs: remove UiLanguage + Model rows from options_section; settings
   popover section (language rows, model rows, cost line); dropdown()
   rework: toggle + deferred anchored popup (options list styling
   unchanged from current popup_row), remove in-flow expansion.
   i18n: add strings if needed (settings title? reuse existing labels:
   ui_language/model rows exist; gear tooltip/accessible text via
   existing fields; add settings_label to all 3 tables if a heading is
   used). Keep completeness tests green (72 fields + any new).
5. Gate (nightly, RUSTFLAGS), release build.
6. Xvfb click-through (recipe in codev/resources/gui-clickthrough.md):
   gear popover open/switch lang/tree screenshots en+ar, model switch,
   ASR dropdown overlay overlap screenshot, outside-click close.
7. Tick ACs, review 16, GPUI.md font/overlay notes, commit.
