# Spec 19 — Job queue / batch transcription

## Goal
Deferred since Spec 1/2/3/6 reviews ("queue/batch UI on the worker
FIFO" in every follow-up list). The worker already processes
`Transcribe` commands FIFO, one at a time; the GUI drives one job at
a time. Add a GUI queue so several files can be transcribed in one
run with the current settings.

## Decisions
- **GUI-owned queue**: `queue: Vec<PathBuf>` of pending media paths
  (the currently running file is not in it). Adding the currently
  selected file uses an "Add to queue" button in Step 1; dropping
  multiple media files on the window enqueues all of them (existing
  single-drop behavior for the path field is retained for the first
  non-media/only path). Exact duplicates are ignored.
- **Transcribe semantics**: if the queue is non-empty, Transcribe
  runs the queue in order (snapshot of current model/language/mode/
  word-timestamps per job, as today); otherwise it runs the
  Step-1 file exactly as before (single-job flow unchanged).
- **Auto-save in batch**: a batch that relied only on the result
  panel would lose every transcript but the last. So each successful
  batch job (including a batch's final job) auto-saves `<stem>.txt`
  next to its source **only if that file does not exist**; if it
  exists, nothing is overwritten and a line is added to the Details
  log. The final job's transcript also stays in the result panel for
  Save-as .srt/.vtt. Single (non-batch) jobs never auto-save.
- **Progress**: while a batch is active the running row prefixes the
  stage label with localized queue position
  (`Queue {current} of {total}: {label}`, bidi-isolated in RTL).
- **Cancel**: the Cancel button cancels the running job **and
  clears the pending queue** (batch-abort semantics; the existing
  "Cancelled." notice covers it). A failed job does not abort the
  batch: the error is logged/shown like today and the next queued
  file starts.
- **Removal**: each queued row has a remove (×) button, usable while
  idle or running (queued items are not yet submitted).
- **Readiness**: starting a batch requires the same ready state as a
  single job; if readiness is lost mid-batch the batch stops after
  the current job (remaining items stay queued).

## Acceptance criteria
- [ ] AC1: Add two files via "Add to queue" (or multi-drop); queue
  list shows both with remove buttons; Transcribe processes them in
  order without further clicks.
- [ ] AC2: Each successful batch job auto-saves `<stem>.txt` next to
  its source when absent; pre-existing `<stem>.txt` is never
  overwritten; final result remains in the panel.
- [ ] AC3: Cancel during a batch stops the current job and empties
  the queue.
- [ ] AC4: Single-file flow unchanged (no queue involved => no
  auto-save, same result panel).
- [ ] AC5: Duplicate adds are ignored; removing a queued item drops
  exactly that item.
- [ ] AC6: New strings are complete in EN/AR/TR with token parity;
  Arabic queue progress is bidi-coherent (isolated numbers).

## Out of scope
- Persisting the queue across launches, per-item settings, parallel
  jobs (worker stays serial), the transcribe-server backend.
