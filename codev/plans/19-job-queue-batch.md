# Plan 19

1. Specs 19 committed (this plan + spec; also carries the Spec 18
   plan wording fix).
2. i18n: add `queue_title`, `add_to_queue`, `remove_from_queue`,
   `queue_added` (`{name}`), `queue_progress`
   (`{current}`/`{total}`/`{label}`) to the struct, `every_field`,
   and all three tables (EN/AR/TR token-identical).
3. app.rs state: `queue: Vec<PathBuf>`, `batch_current/batch_total:
   usize` (0 = inactive). Free helpers `queue_add` (dedup) +
   `queue_remove` with unit tests beside existing app tests.
4. Refactor `start_job` into `start_job_for(media)` + queue-aware
   `start_job`; `can_start`/disabled logic accounts for queue.
   Completion arm: auto-save batch successes (no overwrite), then
   `advance_queue` starts the next item or ends the batch;
   Cancelled clears queue + batch state; worker-dead clears too.
5. UI: "Add to queue" button in Step 1 (clears the path field after
   a successful add, notice `queue_added`); queue card section in
   Step 2 (title, rows with filename + × remove, visible when queue
   non-empty or batch active); running-row label uses
   `queue_progress` while batch active. Multi-drop in `on_drop`:
   media paths enqueue, first path still fills the field when
   nothing was enqueued.
6. Gate (nightly, RUSTFLAGS): fmt, clippy -D warnings, shear, tests.
7. Xvfb click-through (mock, slow delay): add two files, run batch,
   verify order + auto-saved .txt files + final panel; pre-create
   one .txt to verify no overwrite; cancel mid-batch verifies queue
   clears; screenshot AR queue progress.
8. Tick ACs, review 19, commit as `[Spec 19][Review] …`, push.
