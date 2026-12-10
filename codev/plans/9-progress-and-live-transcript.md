# Plan 9

1. Add TranscriptChunk to domain JobEvent and runner WorkerEvent; forward in run_job/worker.
2. Extend run_process to accept on_stdout_line callback; keep returning full stdout.
3. CLI: emit TranscriptChunk for meaningful stdout lines; keep final parse authoritative.
4. App: track live_transcript + job_started; render progress bar + live panel.
5. Tests for chunk forwarding and run_process stdout callback.
6. fmt/clippy/test, review.
