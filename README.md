# cohere-transcribe-desktop

Pick a video **or audio file** from your hard disk → get a local transcript. An extremely
simple Rust desktop app (egui) that transcribes with
[CohereLabs/cohere-transcribe-2.0](https://huggingface.co/CohereLabs/cohere-transcribe-2.0)
— entirely on your machine, no cloud, no Python.

**Supported inputs** (Spec 7): video — mp4, mkv, webm, mov, avi, m4v; audio —
mp3, wav, flac, ogg, m4a, aac, opus. Audio-only files need no video stream: ffmpeg
normalises everything to 16 kHz mono WAV before transcription.

**Scope** (Specs 1–2): choose a media file → ffmpeg extracts 16 kHz mono
audio → the pinned prebuilt `transcribe` binary from
[second-state/cohere_transcribe_rs](https://github.com/second-state/cohere_transcribe_rs)
runs the model → transcript in the GUI → **Save .txt / .srt / .vtt** beside
the source file. Optional **word timestamps** (checkbox) produce timed
subtitle exports. Nano (0.45B) is the default model; Full (2B) is selectable.
Both are cached side by side.

This project is developed with [Codev](https://github.com/cluesmith/codev)
under the **SPIR** protocol (Specify → Plan → Implement → Review).
Start at `codev/specs/1-video-transcription.md`, then
`codev/plans/1-video-transcription.md`, then
`codev/reviews/1-video-transcription.md`; Spec 2 (hardening/multi-platform)
follows the same `2-hardening-extensions.md` naming in each directory.

## Quick start

Prerequisites: Rust (stable) + `ffmpeg` on PATH.

```bash
cargo build --release
./target/release/cohere-transcribe-desktop
```

First launch: the app preflights its runtime pieces (binary, model, ffmpeg)
on a worker thread. If anything is missing or corrupt it says exactly what —
press **⬇ Download / repair missing pieces** and it fetches, into the cache
described below:

- the pinned `transcribe` v2.0.0 release zip for your platform (SHA-256
  verified, unpacked transactionally — see `src/download.rs`), and
- the four model files for the selected size from Hugging Face at a pinned
  revision, each size-checked and `model.safetensors` additionally
  SHA-256-checked (`config.json`, `processor_config.json`,
  `tokenizer.json`, `model.safetensors`). Nano ≈ 0.9 GB; Full ≈ 4.3 GB.

Then: **Browse…** (or drag a file onto the window, or type a path) →
**▶ Transcribe**. Cancel kills the whole child process group cleanly
(Unix; direct child elsewhere). **Save .txt/.srt/.vtt** writes beside the
transcribed file (asks before overwriting). Tick **Word timestamps** for
timed subtitle cues.

## Model choice

| | Nano (default) | Full |
|---|---|---|
| Weights | `CohereLabs/cohere-transcribe-2.0-nano` (0.45B) | `CohereLabs/cohere-transcribe-2.0` (2B) |
| Download | ~0.9 GB | ~4.3 GB |
| RAM at runtime | ~4 GB | ~13 GB |

Languages: Auto-detect (default) or one of
`ar de el en es fr it ja ko nl pl pt vi zh`. Modes: Verbatim (default,
keeps fillers) or Clean.

## Platforms

| Platform | Status |
|---|---|
| Linux x86_64 | ✅ proven end-to-end (real binary + fresh-cache download tests) |
| Linux aarch64 | artifact pinned (upstream SHA-256); runtime unverified |
| macOS (Apple Silicon) | artifact pinned; runtime unverified (`@rpath`/Gatekeeper may need attention on first run) |
| Windows / Intel Mac | ❌ upstream publishes no binary — the app says so instead of downloading a Linux ELF |

Our own code is platform-ready (per-OS cache dirs, `.exe` suffixes,
Windows console suppression); the blocker is upstream artifacts, not the app.

## Cache layout & overrides

Cache root: `$COHERE_TRANSCRIBE_CACHE`, else the platform cache dir
(Linux `$XDG_CACHE_HOME`/`~/.cache`; macOS `~/Library/Caches`; Windows
`%LOCALAPPDATA%`), always + `/cohere-transcribe-desktop`:

```text
bin/            transcribe binary + transcribe-server + libtorch/ (kept together)
                + .complete sentinel marking the verified install
downloads/      cached release zip (reused when its SHA-256 still verifies)
models/nano/    nano weights (4 files, revision-pinned, size-checked)
models/full/    full weights (4 files, revision-pinned, size-checked)
```

Overrides:

- `TRANSCRIBE_BIN=/path/to/transcribe` — use your own binary (highest priority).
- Beside-the-executable `transcribe` wins over the cache copy (packaged layout).
- `FFMPEG_BIN=/path/to/ffmpeg` — non-PATH ffmpeg.
- `COHERE_TRANSCRIBE_MOCK=1` — run the GUI against mock backends (UI testing
  with no weights/ffmpeg).

Manual setup (no in-app download): put the unpacked release contents in
`bin/` (binary and `libtorch/` side by side, as in the zip after removing
the top folder) and the four model files in `models/nano/` / `models/full/`.
The preflight check tells you precisely what is missing.

## Build & test

```bash
cargo build --release     # ordinary Rust: no libtorch, no Python, no env vars
cargo test                # 59 tests, no model weights needed
cargo fmt --check && cargo clippy --all-targets   # gates, must stay green
cargo build --lib --no-default-features           # headless library build (no GUI deps)
```

Optional real-binary checks (skipped unless env is set):

```bash
# Transcribe a fixture with already-downloaded cache:
REAL_TRANSCRIBE_CACHE=$HOME/.cache/cohere-transcribe-desktop \
REAL_SAMPLE_WAV=/path/to/clip-16k.wav REAL_EXPECTED='some expected words' \
  cargo test --test real_binary -- --nocapture

# Full fresh-cache proof: downloads binary + Nano into an empty cache, then transcribes:
DOWNLOAD_E2E=1 REAL_TRANSCRIBE_CACHE=/tmp/so-fresh-cache \
REAL_SAMPLE_WAV=/path/to/clip-16k.wav REAL_EXPECTED='some expected words' \
  cargo test --test download_e2e -- --nocapture
```

`cargo test` covers the store/preflight rules, TXT/SRT/VTT rendering,
mock/fake backends, the persistent worker (JobId tagging, panic survival,
disconnect handling), the ffmpeg preparer (missing/broken/failing states)
and CLI backend against stub executables (argv incl. `--word-timestamps`,
output parsing, exit codes, stderr relay, process-group cancel-kill), and
the download module (pinned revision URLs, per-platform artifact table,
streaming SHA-256, size/SHA mismatch rejection, zip-slip guard, flatten +
exec-bit/symlink preservation); the eframe app's path/save state rules are
unit-tested in `src/app.rs`.

## Architecture (built to grow)

```text
egui App ──WorkerCommand{JobId, JobSpec, CancelToken}──▶ persistent worker thread
   ▲        (owns factory-built backends; FIFO queue point for Spec 3) │
   └──── WorkerEvent{JobId, Stage|Log|Completed|Ready|Capabilities} ──┘
                                   ├─ MediaPreparer (ffmpeg → temp 16 kHz WAV)
                                   └─ Transcriber trait (backend-owned check_ready)
                                        ├─ CliTranscriber      (current; plain + word-timestamp modes)
                                        ├─ MockTranscriber     (tests / UI dev)
                                        └─ future: server mode, in-process libtorch
ModelStore + manifest: ModelDescriptor/ModelSpec (id, repo, revision, per-file size/SHA-256 pins)
render: pure Transcript → TXT / SRT / VTT (word cues grouped; segment/plain fallbacks)
download: per-platform pinned binary zip (SHA-256, transactional unpack) + revision-pinned HF files
```

Why the CLI backend instead of linking the Rust model library directly?
A five-model consultation (Codex, DeepSeek V4 Pro, GLM-5.4, Kimi K3.1 Pro,
Gemini standing in for quota-blocked agy) voted 5–0 for it: fresh clones
build with plain `cargo build` (no libtorch download/`LIBTORCH`/rpath
dance), cancel = kill a child process (the GUI survives a 13 GB model
crash), warm model reload (~0.2 s Nano) is negligible, and tests need no
weights. Full rationale: `codev/specs/1-video-transcription.md`
(Consultation Log). Word timestamps later turned out to be available in the
CLI itself (`--word-timestamps`, probed in Spec 2) and are now parsed and
exported as SRT/VTT behind the same seam. **Remaining flip condition:**
batch queues, streaming partials, or a persistent server — then add a second
`Transcriber` implementation (the worker already owns backends via a
factory, so even a non-`Send` in-process model fits); the GUI, store,
manifest, and renderers do not change.

## Privacy

Local-only inference. Network use is limited to the one-click setup
download of public, pinned, checksum-verified artifacts (binary + model
weights). Your media and transcripts never leave the machine.

## License

Apache-2.0 (model weights Apache-2.0; upstream `transcribe` binary
Apache-2.0 — see its bundled `LICENSE` in the cache `bin/`).
