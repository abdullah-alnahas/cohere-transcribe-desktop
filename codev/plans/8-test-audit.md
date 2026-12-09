# Plan 8 — Test Audit and Fixes

1. Strengthen existing weak tests (ffmpeg prefix, cli_full_model result).
2. Add missing ffmpeg preparer tests (empty output, pre-cancel).
3. Add runner tests (tagged stages forwarded, cancel cleans temp).
4. Add parse_cli_output / render edge-case tests.
5. Add download helper tests (rename_replace, file_matches_spec) — expose file_matches_spec for test via pub(crate) or test in module (already inside module tests? no, tests are in download.rs mod tests but file_matches_spec is private fn in same module — accessible).
6. Add app disabled_reason/repairable_by_download tests.
7. Run fmt/clippy/test, commit.
