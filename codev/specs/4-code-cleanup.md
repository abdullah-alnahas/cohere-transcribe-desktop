# Spec 4 — Code Cleanup (behaviour-preserving, detector-led)

> SPIR iteration 4. Builds on Specs 1–3 (all shipped; HEAD `87bbb9e`).
> Method: the user's 3-layer recipe (deterministic detectors → behaviour-preserving
> simplification skill → tests + small batches + fresh-context review; ponytail rule
> already in global AGENTS.md). Skill loaded: `simplify`.

## Problem statement

Three feature iterations were built fast (Specs 1–3, ~20 commits). Components that were
refactored or superseded along the way (Spec 1 `picked` path, pre-worker runner shapes,
Spec 2/3 seams) may have left dead items, test-only helpers sitting in production code,
unused dependencies, or exact clones behind. Clippy is currently clean, but rustc/clippy
cannot see dead *public* items in a lib crate (everything `pub` looks reachable), and
nothing checks for unused dependencies or clones. Dead code compounds: it pollutes
future context and misleads the next refactor.

## Baked decisions

- **No behaviour change, no tests modified.** The 63-test suite at HEAD is the frozen
  contract: every batch must pass it *unmodified*. A failing batch is reverted
  (`git checkout`/revert) and logged — never fixed forward, never by editing a test.
  Test *additions* are allowed only as characterization tests where a batch touches
  code the current suite doesn't reach, each justified in the ledger.
- **Detectors first, LLM guesses never alone.** Rust layer-1, all report-only until
  a human-readable ledger classifies every finding:
  - `cargo clippy --all-targets` (dead_code/unused lints; bin-crate reachability),
  - `cargo shear` (already installed: unused-dependency detection; machete successor),
  - `cargo modules structure` (module tree/visibility sanity),
  - codebase-memory-mcp graph: inbound-caller analysis for lib `pub` items
    (the "used by real code, not solely by tests" test — graph, not grep),
  - `npx jscpd` report-only attempt for clones (Rust tokenizer support verified or
    recorded N/A — no guessing).
  - Not used, per recipe: Fossil MCP (vendor/`curl|sh` caution, low adoption),
    hosted graph MCPs (code upload; codebase-memory-mcp already covers this),
    cargo-udeps (needs nightly toolchain, not installed; shear covers deps),
    knip/vulture (JS/Python tools, N/A here).
- **Whitelist before deleting.** Classified keep-and-document: framework entrypoints
  (`eframe::App` trait impls `update`/`on_exit`, `main`), error variants and handlers
  (contract, never "unused"), test-support code that real features also use
  (e.g. `mock.rs` backs the shipped `COHERE_TRANSCRIBE_MOCK` mode), and any item whose
  callers include `tests/` integration tests (used-by-real-code in this repo's terms;
  demote visibility only if bin+tests stay green unmodified).
- **Batches by category, one commit each (<~400 lines):** dead items → unused deps →
  exact clones → simplification candidates (ponytail tags: delete / stdlib / native /
  reuse / yagni / shrink). Simplification follows the `simplify` skill: behaviour
  exactly preserved, project conventions kept, clarity over line-count, one change at
  a time, scope limited to what the ledger proves.
- **Fresh-context review** of the total Spec 4 diff by a subagent that didn't write it:
  no observable signature/serialization/error-contract changes, no new deps or
  abstractions, no weakened error handling. (Disclose if quota-failed, Spec 1/3 precedent.)
- **Ratchet gate:** committed `.githooks/pre-commit` (fmt --check, clippy -D warnings,
  cargo shear, cargo test) enabled locally via `core.hooksPath`, plus an
  end-of-session cleanup step in the project `AGENTS.md`. No CI yet (no git remote);
  the hook is the gate, documented in README.
- **Branch deviation (recorded):** the recipe suggests a branch; this repo's SPIR
  precedent is per-phase commits on `master` (no remote/PR infra). Per-category
  commits give the same revert granularity — recorded here as an accepted deviation.

## Acceptance criteria

- [x] AC1 — Freeze recorded: baseline HEAD, test/clippy/fmt status, and detector
  inventory committed with the spec; working tree clean before any batch.
- [x] AC2 (graph Cypher unusable in this dialect — grep evidence substituted, see ledger) — Scan ledger committed (`codev/4-scan-ledger.md`): every detector finding
  with file:line, kind, evidence (detector + graph callers incl. tests-only
  distinction), and classification (delete / demote / dedupe / simplify / whitelist+reason).
- [x] AC3 — Batches applied by category, one commit each, ≤~400 lines per commit;
  full `cargo test` green after every batch with **tests unmodified**; any failed
  batch reverted and logged, never fixed forward.
- [x] AC4 — No behaviour change: no observable changes to CLI output, files written,
  error messages/contracts, or serialization; no new dependencies; no new abstractions
  beyond dedup extraction; error handling nowhere weakened.
- [x] AC5 (fresh subagent quota-failed — disclosed fallback self-review, see review) — Fresh-context review of the Spec 4 diff completed (or quota-disclosure +
  checklist self-review recorded); findings fixed or explicitly logged as accepted.
- [x] AC6 — Ratchet in place: `.githooks/pre-commit` committed and enabled, failing
  on new fmt/clippy/shear/test debt; AGENTS.md end-of-session cleanup step added.
- [x] AC7 — Final gates green (fmt --check, clippy --all-targets, cargo test,
  --no-default-features --lib, release build) and SPIR review written with honest
  metrics (lines/deps removed; "already lean" is an acceptable outcome). AC
  checkboxes ticked with evidence; arch/lessons routing updated if facts changed.

## Explicit non-goals

- Feature work, architecture modernization (no MVVM/DI/repository patterns), queue UI,
  settings persistence, performance tuning, dependency *upgrades* (removal only),
  renaming public API for style, reformatting untouched files beyond rustfmt's own output.

## Risks retained

- Graph (codebase-memory) may miss dynamic dispatch (trait objects are static here —
  known impls are enumerated in code) and `eframe` trait calls from outside the crate.
  Mitigation: whitelist + compile/test gate after every batch; revert-on-fail.
- Small codebase (~3.4k LOC incl. tests): the honest outcome may be few deletions.
  The ledger + ratchet are the durable deliverables either way.
