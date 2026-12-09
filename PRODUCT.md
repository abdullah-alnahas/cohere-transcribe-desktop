# Product — Cohere Transcribe Desktop

> Init-lite (impeccable): inferred from the project brief, Specs 1–2, and the
> user's Spec 3 direction answers. Assumptions are labelled; correct them here
> and later sessions inherit the correction.

## What it is

A local desktop app that turns a video or audio file on disk into a text
transcript (`.txt`, or timed `.srt`/`.vtt` subtitles), entirely on the user's
machine. No accounts, no uploads, no cloud. The speech model (Cohere
Transcribe 2.0, Nano by default) downloads once into a per-user cache and runs
via a bundled CLI binary; ffmpeg extracts 16 kHz audio first.

## Who uses it

- Primary (assumed): a non-technical owner of recordings — lectures, meetings,
  interviews, voice notes — who wants the words out of a file they already have.
- Secondary: technical users who value the local-only privacy guarantee and
  batch-friendly formats.

## The job (Operate mode)

Drop a media file → (sensible defaults already chosen) → Transcribe → read,
copy, or save the transcript next to the source file. Success = the transcript
exists and the user never had to understand models, caches, or ffmpeg.

## Hard constraints

- Local only; nothing leaves the machine. Errors must say what to do, never
  blame — and must never lose the user's file or overwrite their text silently.
- One job at a time (persistent worker); cancel always works; window close
  cancels cleanly.
- egui immediate-mode UI (Rust). No web stack. Logic lives outside the view
  and is unit-tested headlessly; the GUI is a thin view over a worker.
- Readiness (binary + model + ffmpeg) is checked off the GUI thread; a missing
  or corrupt install is repairable from inside the app.

## Voice

Warm and plain. Sentence case. Verb-first buttons ("Transcribe", "Save .txt").
Errors are calm instructions with the fix attached. No emoji standing in for
icons; status is never carried by colour alone.

## Spec 3 direction (user-approved 2026-12-10)

Warm friendly light world — soft cream/sand surfaces, warm amber accent,
rounded corners, generous spacing — arranged as a guided 3-step flow
(1 Pick a file → 2 Settings → 3 Transcribe) at ~780×640. Frontend changes
must not alter backend behaviour or the path/save safety rules proven in
Specs 1–2.
