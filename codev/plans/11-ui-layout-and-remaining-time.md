# Plan 11 — Layout Overhaul + Estimated Remaining Time (designer pass)

1. Designer agent: reorganize `src/app.rs` UI layout (hierarchy, spacing, grouping, progress/live/result distinction). Do not touch `apply_theme` (Spec 10 fonts land after).
2. Designer adds, in app.rs: `current_duration: Option<f64>` + `job_model: Option<ModelSize>` set at job start/cleared on completion; parse `Duration: HH:MM:SS.cc` from Log events in `drain_worker`.
3. Pure helpers + tests: `parse_ffmpeg_duration`, `expected_total_seconds(duration, model)`, `format_remaining(...)`; extend `progress_fraction` to use known-duration estimate.
4. Progress row shows: bar, stage, elapsed, estimated remaining (or "Finishing…").
5. Main agent then integrates Spec 10 fonts/shaping, verifies, commits Spec 10 + 11.
