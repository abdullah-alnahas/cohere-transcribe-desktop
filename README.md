<p align="center">
  <img src="assets/icon/icon.png" alt="Cohere Transcribe app icon" width="128">
</p>

<h1 align="center">Cohere Transcribe</h1>

<p align="center">
  Turn a recording into text — entirely on your computer.<br>
  A simple desktop app that transcribes audio and video files locally with
  <a href="https://huggingface.co/CohereLabs/cohere-transcribe-2.0">Cohere Transcribe</a>,
  in English, Arabic, Turkish, and 11 more languages for transcription.
</p>

<p align="center">
  <a href="https://github.com/abdullah-alnahas/cohere-transcribe-desktop/releases/latest"><img src="https://img.shields.io/github/v/release/abdullah-alnahas/cohere-transcribe-desktop?style=flat-square" alt="Latest release"></a>
  <a href="https://github.com/abdullah-alnahas/cohere-transcribe-desktop/releases"><img src="https://img.shields.io/github/downloads/abdullah-alnahas/cohere-transcribe-desktop/total?style=flat-square" alt="Total downloads"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-blue?style=flat-square" alt="License: Apache-2.0"></a>
</p>

<p align="center">
  Linux · macOS · Windows &nbsp;|&nbsp; No cloud &nbsp;|&nbsp; No Python &nbsp;|&nbsp; Your recordings never leave your machine
</p>

<p align="center">
  <img src="assets/screenshots/hero-en.png" alt="Cohere Transcribe main window: drop a video or audio file, press Transcribe">
</p>

## Contents

- [Why](#why)
- [Download](#download)
- [Quick start](#quick-start)
- [Features](#features)
- [Models](#models)
- [Languages](#languages)
- [Platform support](#platform-support)
- [Privacy](#privacy)
- [Building from source](#building-from-source)
- [Troubleshooting](#troubleshooting)
- [Development](#development)
- [Contributing](#contributing)
- [Credits & license](#credits--license)

## Why

Transcribing a lecture, meeting, or interview usually means uploading
private audio to a cloud service — or wrestling with a command-line tool
that empties your weekend. Cohere Transcribe is a small desktop app that
runs the [Cohere Transcribe 2.0](https://huggingface.co/CohereLabs/cohere-transcribe-2.0)
models entirely offline (after the one-time model download): pick a file,
press one button, get clean text back. It also saves the transcript as
TXT, SRT, or VTT subtitle files next to your recording.

## Download

| Platform | Download | Notes |
|---|---|---|
| Linux (x86_64) | [`.deb`](https://github.com/abdullah-alnahas/cohere-transcribe-desktop/releases/latest) (recommended) · [AppImage](https://github.com/abdullah-alnahas/cohere-transcribe-desktop/releases/latest) · [tarball](https://github.com/abdullah-alnahas/cohere-transcribe-desktop/releases/latest) | Installs with your package manager, adds the app icon and file associations. AppImage/tarball need `ffmpeg` on PATH. |
| macOS (Apple Silicon) | [`.app` zip](https://github.com/abdullah-alnahas/cohere-transcribe-desktop/releases/latest) | Unzip, move "Cohere Transcribe" to Applications. First launch: the build is unsigned, so macOS may warn — right-click the app → Open, or run `xattr -dr com.apple.quarantine "/Applications/Cohere Transcribe.app"`. |
| Windows | [NSIS setup](https://github.com/abdullah-alnahas/cohere-transcribe-desktop/releases/latest) · [portable zip](https://github.com/abdullah-alnahas/cohere-transcribe-desktop/releases/latest) | Unsigned build: SmartScreen may appear — choose "More info → Run anyway". See the platform caveat below about the transcription backend on Windows. |

**Before you start:**

- Internet is needed **once**, on first run, to download the transcription
  model (Nano ≈ 0.9 GB, Full ≈ 4.3 GB) and the pinned `transcribe` binary.
  Everything after that is fully offline.
- [`ffmpeg`](https://ffmpeg.org/) must be installed and on your `PATH`
  (the app extracts audio with it). It is **not** bundled.
  - Linux: `sudo apt install ffmpeg` (or your distro's package)
  - macOS: `brew install ffmpeg`
  - Windows: `winget install Gyan.FFmpeg`

## Quick start

1. Launch **Cohere Transcribe**.
2. On first run the app checks its pieces (binary, model, ffmpeg) and tells
   you exactly what is missing. Press **Download the missing pieces** once.
3. **Choose a file** — browse, drag & drop onto the window, or paste a path.
   Video (mp4, mkv, webm, mov, avi, m4v) and audio (mp3, wav, flac, ogg,
   m4a, aac, opus) files are accepted.
4. Press **Transcribe to text**. Progress, elapsed time, and an honest
   remaining-time estimate are shown while it runs.
5. Copy the transcript, or **Save .txt / .srt / .vtt** next to the source
   file (the app asks before overwriting).

## Features

- **Private by design** — local inference only; the network is used solely
  for the one-click, checksum-verified setup download. Media and
  transcripts never leave your machine.
- **Audio and video** — ffmpeg normalises everything to 16 kHz mono WAV
  before transcription; audio-only files need no video stream.
- **Two models, one click** — Nano (0.45B, default) for speed or Full (2B)
  for accuracy on noisy recordings; both cache side by side.
- **Subtitle-ready exports** — optional word timestamps produce timed
  SRT/VTT cues; plain TXT is always available.
- **English, Arabic, Turkish UI** — full right-to-left Arabic interface
  (mirrored layout, Arabic text renders correctly); switch anytime from
  the gear menu in the titlebar.
- **Honest progress** — stage, elapsed time, and a labelled remaining-time
  estimate (no fake percentages sold as measurements).

## Models

| Model | Size | Download | Best for |
|---|---|---|---|
| Nano (0.45B, default) | 0.45B parameters | ≈ 0.9 GB, ~4 GB RAM | Everyday use; fast, light, accurate enough for clear speech |
| Full (2B) | 2B parameters | ≈ 4.3 GB, ~13 GB RAM | Noisy or far-field recordings where accuracy matters most |

Accuracy note: Nano trails Full on noisy/far-field audio, and recognition
quality varies by language and dialect — Arabic dialects in particular.
Switch models from the gear menu; readiness is re-checked automatically.

Transcription languages (auto-detect by default, or pick one):
`ar de el en es fr it ja ko nl pl pt vi zh` — Arabic, German, Greek,
English, Spanish, French, Italian, Japanese, Korean, Dutch, Polish,
Portuguese, Vietnamese, Chinese.

Modes: **Verbatim** (default, keeps fillers and exact wording) or
**Clean** (tidier sentences).

## Languages

| Kind | Languages |
|---|---|
| Interface | English · العربية (full RTL) · Türkçe |
| Transcription | Arabic, German, Greek, English, Spanish, French, Italian, Japanese, Korean, Dutch, Polish, Portuguese, Vietnamese, Chinese (auto-detect or fixed) |

Turkish is an interface language only; it is not a transcription language.

<p align="center">
  <img src="assets/screenshots/result-ar.png" alt="Arabic interface (RTL) showing a completed Arabic transcript with Save .txt/.srt/.vtt buttons" width="520">
</p>

<p align="center">
  <img src="assets/screenshots/running-en.png" alt="Transcription in progress with progress bar, elapsed time and Cancel button" width="520">
</p>

## Platform support

| Platform | App | Transcription backend |
|---|---|---|
| Linux x86_64 | ✅ | ✅ proven end-to-end |
| Linux aarch64 | ✅ | pinned upstream artifact; runtime unverified here |
| macOS (Apple Silicon) | ✅ | pinned upstream artifact; runtime unverified here |
| macOS (Intel) / Windows | ✅ UI builds | ⚠️ upstream publishes no binary for these — the app says so in-app instead of pretending |

The blocker on the last row is upstream artifacts, not the app: the pinned
`transcribe` binary (from
[second-state/cohere_transcribe_rs](https://github.com/second-state/cohere_transcribe_rs))
ships Linux x86_64/aarch64 and macOS arm64 builds only. If upstream adds
Windows/Intel builds, the app's pinned-artifact table is the only thing to
update.

## Privacy

Local-only inference. The only network activity is the one-click setup
download of public, pinned, SHA-256-verified artifacts (the `transcribe`
binary and the model weights) into a per-user cache. Your media files and
transcripts are never uploaded anywhere.

You can inspect exactly what would be downloaded before pressing the
button; the preflight check names every missing piece.

## Building from source

Requires a **nightly** Rust toolchain (the repo pins it in
`rust-toolchain.toml` — plain `cargo` picks it up automatically) and
`ffmpeg` at runtime. On Debian/Ubuntu, the GUI's system libraries are:

```bash
sudo apt-get install -y libxkbcommon-dev libxkbcommon-x11-dev libfontconfig1-dev libwayland-dev libx11-dev libxcb1-dev ffmpeg
cargo run --release
```

That's it — no libtorch download, no Python, no environment setup. The
headless library (backend, worker, renderers) also builds standalone:
`cargo build --lib --no-default-features`.

See [`GPUI.md`](GPUI.md) for the UI implementation notes (gpui version pin,
text input, overlay patterns, headless testing) — read it before touching
`src/app.rs`.

## Troubleshooting

| Problem | Fix |
|---|---|
| "ffmpeg not found" / "ToolBroken" | Install ffmpeg (see [Download](#download)) or point `FFMPEG_BIN=/path/to/ffmpeg` at it. |
| macOS blocks the app (unsigned) | Right-click → Open once, or `xattr -dr com.apple.quarantine "/Applications/Cohere Transcribe.app"`. |
| Windows SmartScreen warning | "More info → Run anyway" (unsigned build). |
| First-run download interrupted | Just press the download button again — downloads resume into a temp file and only verified files are kept. |
| Out of disk space during download | Nano needs ≈0.9 GB, Full ≈4.3 GB (plus cache). Free space in the cache drive (see below) and retry. |
| Transcription very slow / runs out of RAM | Switch to Nano in the gear menu (Full wants ~13 GB RAM). |
| "No speech detected" | The file may contain no speech (music/tones/silence), or the speech is too quiet/far — try upgrading it (volume normalize) or the Full model. |
| Unsupported file type | Accepted: mp4, mkv, webm, mov, avi, m4v, mp3, wav, flac, ogg, m4a, aac, opus. Anything ffmpeg can decode usually works if you type the path manually. |

**Scope, honestly:** one file at a time (no batch queue), and no speaker
diarization, translation, or summarization. It transcribes; it does not
understand.

### Cache & overrides

Downloads live in a per-user cache — `$COHERE_TRANSCRIBE_CACHE` if set,
else the platform cache dir + `/cohere-transcribe-desktop` (Linux:
`~/.cache/cohere-transcribe-desktop`):

```text
bin/            transcribe binary + bundled libtorch/ + .complete sentinel
downloads/      cached release zip (reused when its SHA-256 still verifies)
models/nano/    Nano weights (4 files, revision-pinned, size-checked)
models/full/    Full weights (4 files, revision-pinned, size-checked)
```

Environment overrides:

- `TRANSCRIBE_BIN=/path/to/transcribe` — use your own binary (highest priority).
- A `transcribe` binary beside the executable wins over the cache copy (packaged layout).
- `FFMPEG_BIN=/path/to/ffmpeg` — non-PATH ffmpeg.
- `COHERE_TRANSCRIBE_UI_LANG=ar|tr|en` — start the UI in that language.
- `COHERE_TRANSCRIBE_MOCK=1` — run the UI against mock backends (UI testing, no weights/ffmpeg needed).

## Development

Built with [Codev](https://github.com/cluesmith/codev) under the **SPIR**
protocol (Specify → Plan → Implement → Review): every iteration is a spec
in `codev/specs/`, a plan in `codev/plans/`, and a review in
`codev/reviews/`. Start at `codev/specs/1-video-transcription.md`.

```bash
cargo test        # 101 tests, no model weights needed
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo shear
cargo build --lib --no-default-features   # headless library, no GUI deps
```

A pre-commit ratchet (`.githooks/pre-commit`, wired via
`core.hooksPath`) runs fmt/clippy/shear/tests. Optional real-binary checks
are env-gated (`REAL_TRANSCRIBE_CACHE`, `REAL_SAMPLE_WAV`/`REAL_MEDIA`,
`REAL_EXPECTED`, `DOWNLOAD_E2E=1`) — see `tests/`.

Architecture in one picture: the gpui view owns application state and a
50 ms polling drain over the worker's event channel; a persistent worker
thread owns factory-built backends (`MediaPreparer` = ffmpeg,
`Transcriber trait` = the pinned CLI today) behind `JobId`-tagged events.
The GUI, store, manifests, and TXT/SRT/VTT renderers are backend-agnostic
by design.

## Contributing

Issues and pull requests are welcome — see
[CONTRIBUTING.md](CONTRIBUTING.md). Please **never attach audio/video
files to issues**: recordings are private, and GitHub can't transcribe
them anyway. Describe the problem (app version, OS, exact on-screen
message, what the log panel in "Details and activity log" says) instead.

## Credits & license

- Models: [CohereLabs/cohere-transcribe-2.0](https://huggingface.co/CohereLabs/cohere-transcribe-2.0)
  (Nano and Full), Apache-2.0.
- Transcription binary: pinned
  [`transcribe` CLI](https://github.com/second-state/cohere_transcribe_rs)
  from second-state (Apache-2.0); fetched on first run into the local cache.
- UI: [gpui](https://github.com/zed-industries/gpui) (Zed Industries).
- Audio extraction: [ffmpeg](https://ffmpeg.org/) (system prerequisite).
- Fonts: Inter and Noto Sans Arabic, SIL Open Font License 1.1 (texts in
  `assets/fonts/`); IBM Plex Sans Arabic (OFL) is embedded by the shaping
  library tests.

App code: Apache-2.0 — see [`LICENSE`](LICENSE). Model weights are
Apache-2.0 under Cohere's terms; fonts are OFL 1.1.
