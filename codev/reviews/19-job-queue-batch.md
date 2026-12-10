# Review 19 — Job queue / batch transcription

On every follow-up list since Spec 1 ("queue/batch UI on the worker
FIFO"). The worker already ran jobs FIFO; this adds the GUI queue.

## What changed
- i18n: `queue_title`, `add_to_queue`, `remove_from_queue`,
  `queue_added`, `queue_progress` in EN/AR/TR (token parity;
  `every_field` 73→78).
- State: `queue: Vec<PathBuf>` + `batch_current/batch_total`;
  pure helpers `queue_add` (exact-duplicate rejection) with unit
  tests. `PollSnapshot` gained queue/batch fields.
- `start_job` split into queue-aware `start_job` +
  `start_job_for(media)`; completion arm auto-saves batch successes
  (`<stem>.txt`, never overwriting, Details-log line either way) and
  `advance_queue` starts the next item. Cancel (button or completion)
  clears queue+batch; worker-death clears too; a failed job logs and
  the batch continues; readiness loss stops the batch with items
  still queued (counters reset for the next manual run).
- UI: "Add to queue" in Step 1 (enqueues + clears the field +
  notice), queue card with numbered rows and × remove buttons
  between Options and Step 2, running label prefixed with
  `Queue {current} of {total}: …` while a batch is active,
  multi-file drops enqueue all media paths (first-path field fill
  retained when nothing enqueued).
- `button_div` id parameter widened to `impl Into<SharedString>`
  for dynamic queue-remove ids.

## Evidence
- Gate: fmt, clippy `-D warnings`, shear clean; 110 tests pass
  (1 new queue helper test; i18n completeness/parity green).
- Xvfb click-through (mock, 8 s/job): added `a.mp3`+`b.mp3` via
  Add-to-queue (queue card + "Added to queue: b.mp3" notice);
  Transcribe showed `Queue 1 of 2: Transcribing... (4s elapsed)`
  with only `b.mp3` pending; after completion `a.txt` existed with
  the transcript while pre-seeded `b.txt` ("keep me") was untouched;
  final panel showed b's transcript. A second run cancelled
  mid-batch showed "Cancelled.", queue section gone, no files
  written. Screenshots: `spec19-*.png`.
- AC6 (Arabic queue progress) is covered by construction
  (`Strings::render` isolates current/total/label in RTL, same
  mechanism verified in the locale bugfix); not separately
  screenshot-verified this iteration.

## Notes
- Batch snapshots settings per job from the view at submit time
  (same as single jobs); changing Options mid-batch affects later
  items — acceptable and arguably desired.
- Queue is not persisted (Spec 18 out-of-scope list); a future
  iteration could store paths in settings.txt.
