# Plan 12 — gpui Migration

1. **Docs:** this spec + plan committed first.
2. **Extract helpers (egui still builds):** move
   parse_ffmpeg_duration / expected_total_seconds / progress_fraction /
   format_remaining / format_elapsed / stage_label (+ their tests) from
   src/app.rs to new lib module `src/progress.rs`; app.rs imports them.
   Gate green; commit.
3. **Spike gpui:** swap `eframe` → `gpui = "0.3"` (feature `gui`), minimal
   main.rs window with a static div + embedded fonts; read the vendored
   gpui-0.3.0 source in ~/.cargo/registry for exact APIs (Render/Element
   signatures, EntityInputHandler, on_drop::<ExternalPaths>, clipboard,
   cx.spawn/timer, uniform_list/scroll). Check `vulkaninfo` for lavapipe
   (headless rendering under Xvfb).
4. **Arabic spike decision:** render the mock Arabic sentence as logical
   text; screenshot. Native shaping OK → no textshape on GUI path.
   Broken → keep shape_for_display.
5. **Port the view** (src/app.rs rewrite + src/text_input.rs in bin):
   theme constants, shell layout, Step 1 (input + Browse via rfd background
   spawn + drag-drop), Options (model/language/style/word-timestamps),
   Step 2 (Transcribe/Cancel, progress bar, elapsed/ETA), Live transcript
   panel, Result card (copy/save txt/srt/vtt), Details log. Worker polling
   loop via cx.spawn. Mock env overrides preserved.
6. **Verify:** gate (fmt/clippy/test/shear), release build, Xvfb/openbox
   click-through (type → transcribe → running screenshot → cancel →
   complete → save), Arabic screenshot evidence.
7. **Review doc** `codev/reviews/12-gpui-migration.md`; commit.
