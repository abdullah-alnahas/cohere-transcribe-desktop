# Review 11 — UI Layout Overhaul and Estimated Remaining Time

## User complaints addressed
1. "It doesn't show remaining time to finish" (and "have you rebuilt?").
2. "It is so ugly! The UI elements are not organized well."

## Remaining-time estimate (honest, labelled)
- Media duration is parsed from ffmpeg's `Duration: HH:MM:SS.cc` log
  line (`parse_ffmpeg_duration`, first line wins) during extraction
  and stored per job (`current_duration` + `job_model`, cleared on
  completion/disconnect).
- Expected total = 2s overhead + duration/rate (Nano 15× realtime,
  Full 4× — conservative vs the ≈28× slope measured on this machine).
- Progress row now shows stage + elapsed + `~m:ss left (estimate)`,
  switching to "Finishing…" once elapsed passes the estimate; with no
  known duration nothing is shown (no fake ETA).
- Known-duration progress fraction uses elapsed/expected inside the
  Transcribing band, capped at 0.90 (1.0 is reserved for Done);
  unknown duration keeps the Spec 9 time-asymptote.
- All helpers pure and unit-tested: duration parsing (real line, N/A,
  garbage), model rates, known-vs-unknown fraction (0.675 at e/2,
  ≤0.90 cap), remaining/Finishing labels.

## Layout pass (designer subagent, Muse Ember 1.1 Free)
- Hierarchy preserved: file → Options → primary action → progress →
  live transcript → result → Details/log. Warm theme, copy, and all
  behaviors unchanged.
- Consistent spacing: section gaps unified to 16px, title-to-card 6px,
  card inner margin 10→14px.
- Panels made distinct: live panel = warm tint + amber border;
  result = white card + stronger 1.5px amber border; progress bar
  given explicit height (12px), Cancel right-aligned; save buttons
  wrap instead of overflowing.

## Evidence
- Full gate green (`cargo test`, clippy -D warnings, fmt, shear).
- Release binary rebuilt (`cargo build --release`) — the earlier
  "have you rebuilt?" issue was a stale binary; run
  `target/release/cohere-transcribe-desktop`.
- In-app screenshot verification is blocked by the headless
  environment (no X11 WM; see `codev/resources/gui-clickthrough.md`),
  recorded in Spec 11 AC5 rather than claimed.
