# Contributing

Thanks for your interest! Issues and pull requests are welcome.

## Reporting bugs

Please include:

- App version and operating system
- What you did, what you expected, and what happened
- The exact on-screen message, plus anything relevant from the
  **Details and activity log** panel in the app

**Never attach audio or video files to issues.** Recordings are private,
and GitHub cannot transcribe them — describe the problem instead (file
format, approximate length, language, noisy/clear speech).

## Pull requests

- Keep changes focused; this project is developed in small, reviewed
  iterations (`codev/specs/`, `codev/plans/`, `codev/reviews/`).
- The build needs a **nightly** Rust toolchain (pinned in
  `rust-toolchain.toml`) plus `ffmpeg` at runtime. See the "Building
  from source" section of the README, and read `GPUI.md` before changing
  UI code.
- Before submitting, make sure the gates pass:

  ```bash
  cargo fmt --check
  cargo clippy --all-targets -- -D warnings
  cargo test
  cargo shear
  ```

- A pre-commit ratchet in `.githooks/` runs the same checks; wire it up
  with `git config core.hooksPath .githooks`.

## License

Contributions are made under the Apache-2.0 license (see `LICENSE`).
