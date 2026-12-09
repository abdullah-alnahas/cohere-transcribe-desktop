# Review 7 — Audio File Input

## Summary

Audio-only files were already transcribable (proven on a real MP3 through the full pipeline),
but were only implicitly supported. This iteration makes audio a first-class input: explicit
audio filter in the picker, neutral path hint, a regression test pinning the extensions, and
README documentation. No pipeline changes were needed.

## Real-test evidence

- `REAL_MEDIA=real-clip.mp3` through `tests/real_pipeline.rs`: transcript
  "The quick brown fox jumps over the lazy dog." (2.23s) with real ffmpeg, binary and weights.

## Spec compliance

- [x] AC1: `AUDIO_EXTENSIONS` const; dialog filters "Audio and video" + "Audio files only"; typed path still accepts every supported extension.
- [x] AC2: hint now `e.g. /path/to/recording.mp4` (no video-only wording); hero already said video or audio.
- [x] AC3: `audio_and_video_extensions_are_all_accepted` unit test; 67 tests, clippy `-D warnings`, fmt green.
- [x] AC4: README lists supported video and audio formats and explains the 16 kHz normalisation.
- [x] AC5: this review.

## Deviations

None.

## Metrics

- Commits: spec+plan, phase commit. Diff: src/app.rs (+~20), README (+4).
- Tests: 66 → 67.

## Lessons

- "Already works" still deserves a test and a label: silent support regresses silently.

## Technical debt / follow-ups

- The pipeline treats every extension identically; per-format validation errors come from
  ffmpeg's own diagnostics (now prefixed with an actionable sentence, Spec 5).
