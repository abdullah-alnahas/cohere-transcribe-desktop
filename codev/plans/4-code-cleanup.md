# Plan 4 — Code Cleanup (SPIR iteration 4)

Spec: `codev/specs/4-code-cleanup.md`. Method: user's 3-layer recipe —
deterministic Rust detectors (clippy / cargo-shear / cargo-modules /
codebase-memory-mcp graph / jscpd attempt) → ledger classification →
category batches with frozen tests → fresh-context review → ratchet gate.
Skill: `simplify` (behaviour-exact, one change at a time, revert on failure).

Baseline frozen at spec time: HEAD `87bbb9e`, tree clean, 63 tests green,
clippy 0 warnings, fmt clean. Tests are never modified to pass a batch.

## Phase 1 — Freeze + scan (report-only) → ledger

Run every detector report-only and write `codev/4-scan-ledger.md`:
clippy all-targets with dead_code/unused emphasis; `cargo shear`;
`cargo modules structure`; codebase-memory graph inbound-caller analysis for
every lib `pub` item (prod vs tests-only callers); `npx jscpd` clone attempt
(Rust support verdict recorded either way). Classify each finding:
delete / demote-visibility / dedupe / simplify(potential) / whitelist+reason.
Ponytail tags for simplification candidates (delete/stdlib/native/reuse/yagni/shrink).
Commit: ledger only. `[Spec 4] Scan: detector ledger for cleanup batches`

## Phase 2 — Cleanup batches by category

One category per commit, ≤~400 lines, full `cargo test` after each:
1. dead items (zero prod+test callers, not whitelisted),
2. unused deps (shear) + any resulting unused imports,
3. exact clones (jscpd/manual-confirmed only; near-dup only if trivially safe),
4. simplification (ledger-tagged, one op at a time per simplify skill).
Failure ⇒ revert that batch, log in ledger, continue. Characterization test
additions only where a touched area has no coverage (justified in ledger).
Commits: `[Spec 4][Phase: cleanup-<category>] refactor: ...` (tests unmodified).

## Phase 3 — Fresh-context review

Read-only subagent review (did not write the code) of `87bbb9e..HEAD` diff:
no observable signature/serialization/error-contract changes, no new deps,
no weakened error handling, no test modifications. Findings fixed in a small
follow-up commit or logged accepted with reasons. Quota-failure ⇒ disclosed
checklist self-review (Spec 1/3 precedent).

## Phase 4 — Ratchet gate

Add `.githooks/pre-commit` (fmt --check; clippy --all-targets -D warnings;
cargo shear; cargo test), enable locally (`git config core.hooksPath .githooks`),
verify it runs clean and catches a deliberate violation (test: temp break,
hook fails, restore). Append end-of-session cleanup step to project `AGENTS.md`.
Note in README. Commit: `[Spec 4][Phase: ratchet] feat: ...`

## Phase 5 — Verify + SPIR review

Final gates: fmt --check, clippy, cargo test, `--no-default-features --lib`,
release build. Tick ACs in spec with evidence; write
`codev/reviews/4-code-cleanup.md` (ledger outcomes, per-batch results incl.
any reverts, metrics: lines/deps removed, review outcome, debt). Update
arch/lessons routing only if facts changed. Commit:
`[Spec 4] Review: cleanup batches, ratchet gate, lessons routing`

## Machine-readable status

```json
[
  {"phase": 1, "name": "freeze-scan-ledger", "status": "completed"},
  {"phase": 2, "name": "cleanup-batches", "status": "pending"},
  {"phase": 3, "name": "fresh-context-review", "status": "pending"},
  {"phase": 4, "name": "ratchet-gate", "status": "completed"},
  {"phase": 5, "name": "verify-review", "status": "completed"}
]
```
