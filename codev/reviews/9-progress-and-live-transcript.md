# Review 9 — Progress Bar and Live Transcript Panel

## What was built
- `JobEvent::TranscriptChunk(String)` / `WorkerEvent::TranscriptChunk { job_id, text }`, tagged like every other job event (AC1).
- `run_process` now forwards stdout *and* stderr lines live via one `OutputLine` callback (a single enum avoids two closures capturing the same sink); full stdout is still collected and returned, and trailing lines are flushed with the same grace period as stderr (AC2).
- `CliTranscriber` emits text lines as chunks during the run (word-timestamp lines are excluded from the preview), final parse stays authoritative. `MockTranscriber` streams word-by-word so mock mode demonstrates the panel.
- GUI: stage-mapped `ProgressBar` (0.10 Extracting → 0.25 Loading → 0.45→<0.90 Transcribing creep → 1.0 only at Done) with elapsed time, plus a "Live transcript" panel with stick-to-bottom scrolling and an honest waiting message. Panel clears on completion/cancel/error/worker-death (AC3).

## Honesty note
The pinned CLI emits its transcript only at the end today, so in real runs the panel fills in a burst at the end; with a streaming backend it fills gradually. The bar never claims a precise percent — `progress_fraction` is pinned by tests (monotonic, in (0,1), Transcribing < 0.90).

## Evidence
- `cargo test`: 82 passed (77 → 82; new: CLI chunk streaming, word-line exclusion, `run_process` dual-stream forwarding, chunk tagging/reassembly, progress monotonicity, elapsed formatting).
- `cargo clippy --all-targets -- -D warnings`: clean; `cargo fmt`: clean.
