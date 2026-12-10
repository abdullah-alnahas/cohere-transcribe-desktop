# Spec 9 — Progress Bar and Live Transcript Panel

## Goal
Show transcription progress and a live transcript/stream panel while a job runs.

## Reality check
- The pinned CLI backend emits the transcript on stdout at the end (and word-timestamp lines at end); ffmpeg emits stderr progress lines. There is no trustworthy percent-complete signal.
- Therefore progress is honest/coarse: a stage-based progress bar (Extracting audio -> Transcribing -> Done) with an animated/indeterminate feel when the exact percent is unknown, plus elapsed time.

## Decisions
- Add `JobEvent::TranscriptChunk(String)` / `WorkerEvent::TranscriptChunk` so stdout lines can be surfaced as they arrive (future-proof; also works if backend streams).
- Refactor `run_process` to forward stdout lines via callback (in addition to returning full stdout) so the CLI can emit chunks live.
- UI: when running, show a progress bar (stage-mapped fraction) + stage label + elapsed seconds; show a "Live transcript" panel that accumulates transcript chunks (or shows "(waiting for transcript…)" until first chunk). Keep the existing log panel.
- On completion, the existing result card still shows the final transcript.

## Acceptance criteria
- [x] AC1: Worker/domain carry TranscriptChunk events tagged with JobId.
- [x] AC2: CLI runner streams stdout lines as TranscriptChunk events during transcription.
- [x] AC3: GUI shows a progress bar + elapsed time during run and a live transcript panel that updates as chunks arrive.
- [x] AC4: Existing tests pass; new tests cover chunk forwarding/parsing path.
- [x] AC5: fmt/clippy/test green.
