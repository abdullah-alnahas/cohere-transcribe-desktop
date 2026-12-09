# Plan 7 — Audio File Input

```json
[
  {"phase": 1, "name": "audio-filters-and-copy", "status": "completed"},
  {"phase": 2, "name": "verify-review", "status": "completed"}
]
```

## Phase 1 — Audio filters, copy and regression test

- `src/app.rs`: add `AUDIO_EXTENSIONS` (mp3, wav, flac, ogg, m4a, aac, opus); `browse_for_file`
  adds two filters: "Audio and video" (MEDIA_EXTENSIONS) and "Audio files only" (AUDIO_EXTENSIONS);
  path hint becomes `e.g. /path/to/recording.mp4`.
- New unit test `audio_and_video_extensions_are_all_accepted`: every AUDIO_EXTENSIONS entry is
  in MEDIA_EXTENSIONS; mp4/mkv are in it; no duplicates.
- `README.md`: document supported video and audio formats; note audio needs no video stream.

Gate: `cargo test`, fmt, clippy.

## Phase 2 — Verify and review

Re-run the real audio pipeline test (MP3) as final proof, write
`codev/reviews/7-audio-input.md`, tick ACs, commit.
