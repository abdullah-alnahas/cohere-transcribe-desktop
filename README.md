# cohere-transcribe-desktop

Pick a video from your hard disk → get a local transcript. An extremely
simple Rust desktop app (egui) that transcribes with
[CohereLabs/cohere-transcribe-2.0](https://huggingface.co/CohereLabs/cohere-transcribe-2.0)
— entirely on your machine, no cloud, no Python.

**v1 scope** (Spec 1): choose a media file → ffmpeg extracts 16 kHz mono
audio → the pinned prebuilt `transcribe` binary from
[second-state/cohere_transcribe_rs](https://github.com/second-state/cohere_transcribe_rs)
runs the model → transcript in the GUI → **Save .txt** beside the source
file. Nano (0.45B) is the default model; Full (2B) is selectable. Both are
cached side by side.

This project is developed with [Codev](https://github.com/cluesmith/codev)
under the **SPIR** protocol (Specify → Plan → Implement → Review).
Start at `codev/specs/1-video-transcription.md`, then
`codev/plans/1-video-transcription.md`, then
`codev/reviews/1-video-transcription.md`.

## Quick start

Prerequisites: Rust (stable) + `ffmpeg` on PATH.

```bash
cargo build --release
./target/release/cohere-transcribe-desktop
```

First launch: the app preflights its runtime pieces. If anything is
missing it says exactly what — press **⬇ Download missing pieces** and it
fetches, into the cache described below:

- the pinned `transcribe` v2.0.0 Linux x86_64 release zip (SHA-256 verified,
  see `src/download.rs`), and
- the four model files for the selected size from Hugging Face
  (`config.json`, `processor_config.json`, `tokenizer.json`,
  `model.safetensors`). Nano ≈ 0.9 GB; Full ≈ 4.3 GB.

Then: **Browse…** (or drag a file onto the window, or type a path) →
**▶ Transcribe**. Cancel kills the child processes cleanly. **💾 Save .txt**
writes `<video-stem>.txt` next to your media file.

## Model choice

| | Nano (default) | Full |
|---|---|---|
| Weights | `CohereLabs/cohere-transcribe-2.0-nano` (0.45B) | `CohereLabs/cohere-transcribe-2.0` (2B) |
| Download | ~0.9 GB | ~4.3 GB |
| RAM at runtime | ~4 GB | ~13 GB |

Languages: Auto-detect (default) or one of
`ar de el en es fr it ja ko nl pl pt vi zh`. Modes: Verbatim (default,
keeps fillers) or Clean.

## Cache layout & overrides

Cache root: `$COHERE_TRANSCRIBE_CACHE`, else `$XDG_CACHE_HOME`, else
`~/.cache`, always + `/cohere-transcribe-desktop`:

```text
bin/            transcribe binary + transcribe-server + libtorch/ (kept together)
models/nano/    nano weights (4 files)
models/full/    full weights (4 files)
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
cargo test                # 30+ tests, no model weights needed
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

`cargo test` covers the store/preflight rules, TXT rendering, mock/fake
backends, the job runner (incl. temp cleanup), the ffmpeg preparer and CLI
backend against stub executables (argv, exit codes, stderr relay,
cancel-kill), and the download module (pinned URLs, SHA-256, zip flatten +
exec-bit preservation).

## Architecture (built to grow)

```text
egui App ──JobSpec/CancelToken──▶ JobRunner (one worker thread, mpsc events)
                                   ├─ MediaPreparer (ffmpeg → temp 16 kHz WAV)
                                   └─ Transcriber trait
                                        ├─ CliTranscriber      (v1, this release)
                                        ├─ MockTranscriber     (tests / UI dev)
                                        └─ future: server mode, in-process libtorch
ModelStore: every path (binary resolution, cache, model dirs, preflight)
render: pure Transcript → TXT now; SRT/VTT later, no backend change
download: pinned binary zip (SHA-256) + HF model files into the cache
```

Why the CLI backend instead of linking the Rust model library directly?
A five-model consultation (Codex, DeepSeek V4 Pro, GLM-5.4, Kimi K3.1 Pro,
Gemini standing in for quota-blocked agy) voted 5–0 for it: fresh clones
build with plain `cargo build` (no libtorch download/`LIBTORCH`/rpath
dance), cancel = kill a child process (the GUI survives a 13 GB model
crash), warm model reload (~0.2 s Nano) is negligible, and tests need no
weights. Full rationale: `codev/specs/1-video-transcription.md`
(Consultation Log). **Flip condition:** batch queues, structured word
timestamps in exports, streaming partials, or upstream packaging changes —
then add a second `Transcriber` implementation behind the same trait; the
GUI, runner, store, and renderers do not change.

## Privacy

Local-only inference. Network use is limited to the one-click setup
download of public, pinned, checksum-verified artifacts (binary + model
weights). Your media and transcripts never leave the machine.

## License

Apache-2.0 (model weights Apache-2.0; upstream `transcribe` binary
Apache-2.0 — see its bundled `LICENSE` in the cache `bin/`).
