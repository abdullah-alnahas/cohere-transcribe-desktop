# Spec 4 Review — Code Cleanup (behaviour-preserving, detector-led)

> SPIR iteration 4. Spec: `codev/specs/4-code-cleanup.md`. Ledger: `codev/4-scan-ledger.md`.
> Method: user's 3-layer recipe — deterministic detectors first (report-only), then
> behaviour-preserving batches gated by the unmodified test suite, then a committed
> ratchet so cleanup does not regress.

## Summary

The codebase was already lean (clippy clean, no unused deps, 1.13% duplication).
Spec 4's durable output is therefore mostly *proof + prevention*: a classified
ledger of everything the detectors found, three small gated batches, and a
pre-commit ratchet. One dead accessor deleted, nine visibility demotions,
three test-only helpers `#[cfg(test)]`-gated, one exact-clone pair unified.
63 tests passed unmodified after every batch; no behaviour, dependency, or
error-contract changes.

## Spec compliance

- [x] AC1 — Freeze recorded (HEAD `87bbb9e`, 63 tests green, fmt/clippy clean,
  detector inventory) in the ledger; tree was clean before any batch.
- [x] AC2 — Ledger committed (`e57bb8b`) with per-finding file:line, evidence and
  classification. Deviation: the codebase-memory Cypher inbound-count query returned
  identical garbage aggregates in this dialect and was discarded; per-suspect grep
  evidence (stronger here) substituted and recorded.
- [x] AC3 — Batches by category, one commit each, all ≪400 lines: visibility
  (`7bcf567`), dedupe (`24d9272`), simplify (evaluated — no changes, see below).
  Full suite green unmodified after each; the one failed demotion was reverted
  and logged, never fixed forward.
- [x] AC4 — No behaviour change: visibility-only edits + one semantics-identical
  extraction (`ensure_success`); zero diff in `tests/`, `Cargo.toml`/`Cargo.lock`
  verified by `git diff`; error messages/contracts unchanged.
- [x] AC5 — Fresh-context subagent review **quota-failed** (OpenCode Go limit,
  disclosed — third occurrence, Specs 1/3 precedent). Fallback applied: in-thread
  self-review of `87bbb9e..HEAD` + mechanical diff verification (no test/Cargo
  changes; `ensure_success` match arms identical to both replaced sites).
- [x] AC6 — Ratchet committed (`c7c0e05`): `.githooks/pre-commit` runs
  fmt → clippy `-D warnings` → cargo shear → cargo test, enabled via
  `core.hooksPath`; deliberate-violation smoke blocked a commit at the fmt step;
  the ratchet commit itself passed the full gate. AGENTS.md end-of-session step added.
- [x] AC7 — Final gates green: fmt/clippy/shear/tests (63), `--no-default-features`
  lib (43), release build (41s, 17.5 MB). This review + ledger outcomes + routing.

## Deviations & honest notes

- **Graph evidence substituted:** codebase-memory inbound-count Cypher was broken
  (identical aggregates every row). Recorded in the ledger; grep + compiler gates
  carried the proof. Lesson: sanity-check evidence shape before trusting counts.
- **`check_ready` whitelist correction:** the scan demotion list included
  `ModelStore::check_ready`, but the first batch gate caught
  `tests/download_e2e.rs` (separate crate) using it — demotion reverted, item
  whitelisted. The revert-on-fail design worked exactly as intended.
- **Test-only helpers:** demoting `is_supported_code` / `is_model_complete` /
  `with_root_and_exe_dir` to `pub(crate)` surfaced clippy `dead_code` (never used
  in prod lib) — resolved with `#[cfg(test)]`, keeping tests byte-unmodified.
- **Simplify batch intentionally empty:** no `todo!`/dead allowances anywhere;
  longest functions are the egui `update()` view (395 lines, just restructured in
  Spec 3), `run_process` (146) and `ensure_binary` (134) — coherent linear cores.
  No spot passed the behaviour-exact + strictly-clearer bar. Recorded, not forced.
- **Branch deviation** (pre-recorded in spec): per-category commits on `master`
  per repo precedent instead of a cleanup branch.

## Metrics

- Commits: `37165b3` spec, `0254fe2` plan, `e57bb8b` ledger, `7bcf567` visibility,
  `24d9272` dedupe, `c7c0e05` ratchet, + this review.
- Code delta (87bbb9e..ratchet): 8 src files, ~+272/−35 lines incl. docs;
  functional deletions: 1 dead accessor (5 lines), 1 unused derive; dedupe net −1
  line but −2 duplicated exit-mapping sites.
- Dependencies: unchanged (shear clean before and after).
- Tests: 63 throughout — byte-unmodified (`git diff` proves it).

## Lessons learned

- The gate caught the one wrong classification automatically — revert-on-fail with
  unmodified tests is a better safety property than careful pre-analysis.
- `#[cfg(test)]`-gating is the clean fate for test-only helpers in a lib crate:
  no visibility whack-a-mole, no dead-code warnings, tests untouched.
- Evidence sanity checks matter: identical Cypher aggregates per row was an
  obvious tell that the query dialect was wrong; the ledger says so plainly.
- Subagent quota failures are now a recurring environmental constant (Specs 1, 3, 4)
  — design the fallback (disclose + verified self-review) as normal procedure.

## Technical debt & follow-ups

- Ratchet is local-only until the repo gets a remote/CI; then mirror the hook in CI.
- `update()` at 395 lines remains the biggest single function — acceptable for egui,
  revisit only if a feature forces it.
- Spec 5 candidates unchanged from Spec 3 review: queue/batch UI on the worker FIFO,
  settings persistence, bundled-font limits, server backend.
