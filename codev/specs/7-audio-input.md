# Spec 7 — Audio File Input as a First-Class Input

> SPIR iteration 7. User request (2026-12-10): "next codev SPIR iteration: support audio file input."

## Real-test evidence (done before writing this spec)

- An MP3 made from the known fixture was run through the real pipeline
  (`tests/real_pipeline.rs`, real ffmpeg + real transcribe binary + real Nano weights):
  transcript "The quick brown fox jumps over the lazy dog." in 2.23s. Audio already works
  end-to-end because ffmpeg normalises it to 16 kHz mono WAV before the CLI sees it.
- `MEDIA_EXTENSIONS` (src/app.rs:26) already lists audio: mp3, wav, flac, ogg, m4a, aac, opus.
- The hero copy already says "Drop a video or audio file here".

## What is missing (the actual scope)

- The file dialog has one generic "Media files" filter; audio users must hunt for their file.
- The path hint only shows a video example (`/path/to/video.mp4`), implying video-only.
- No test pins the audio extensions as intentional; a refactor could silently drop them.
- README does not spell out supported audio formats.

## Baked decisions

- Add an explicit `AUDIO_EXTENSIONS` const and offer two dialog filters, "Audio and video"
  then "Audio files only", keeping the typed-path fallback unchanged.
- Hint text becomes a neutral example: `e.g. /path/to/recording.mp4` plus an audio hint via
  the dialog filter names (the field stays one line).
- Unit test: every audio extension is contained in MEDIA_EXTENSIONS (and representative
  video extensions too), so the support cannot regress silently.
- README: list supported video and audio extensions and state that audio is transcribed the
  same way (no video stream needed).
- No pipeline changes: ffmpeg already handles audio-only input; this iteration makes the
  support explicit, tested and documented.

## Acceptance criteria

- [ ] AC1: `AUDIO_EXTENSIONS` const + two dialog filters; typed path still accepts any supported extension.
- [ ] AC2: Hover/hint copy no longer implies video-only; hero copy unchanged (already says video or audio).
- [ ] AC3: Unit test asserts audio extensions are part of the accepted media set; 66 tests + clippy + fmt green.
- [ ] AC4: README documents supported video/audio formats.
- [ ] AC5: SPIR review written, ACs ticked.
