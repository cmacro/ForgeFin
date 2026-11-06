---
name: tdd
description: Test-driven development for this repo's Rust backend only (src-tauri, cargo test -p forgefin). Use when building features or fixing bugs test-first, when the user mentions "red-green-refactor", or before any logic that touches money, vouchers or SQL. Blocked until the Phase 0.0 test-infrastructure tickets in TODO.md are done.
---

# Test-Driven Development

TDD is the red → green loop. This skill is the reference that makes that loop produce tests worth keeping: what a good test is, where tests go, the anti-patterns, and the rules of the loop. Every section applies on every cycle: consult them before and during the loop, not after.

When exploring the codebase, read `GLOSSARY.md` (if it exists) so test names and interface vocabulary match the project's domain language, and respect ADRs in the area you're touching.

## What a good test is

Tests verify behavior through public interfaces, not implementation details. Code can change entirely; tests shouldn't. A good test reads like a specification: "user can checkout with valid cart" tells you exactly what capability exists, and it survives refactors because it doesn't care about internal structure.

See [tests.md](tests.md) for examples and [mocking.md](mocking.md) for mocking guidelines.

## Seams: where tests go

A **seam** is the public boundary you test at: the interface where you observe behavior without reaching inside. Tests live at seams, never against internals.

**Test only at pre-agreed seams.** Before writing any test, write down the seams under test and confirm them with the user. No test is written at an unconfirmed seam. You can't test everything, so agreeing the seams up front is how testing effort lands on the critical paths and complex logic instead of every edge case.

Ask: "What's the public interface, and which seams should we test?" Give each proposed seam a one-line note on what it catches and what it misses.

When the shape of that interface is itself in question (how deep the module is, where the seam belongs, what the interface should expose), call the Skill tool with "codebase-design" for the vocabulary. It is the shared source of the module, interface, depth, seam, adapter, leverage and locality terms, and it is a reference to consult, not a session to run.

## Anti-patterns

- **Implementation-coupled**: mocks internal collaborators, tests private methods, or verifies through a side channel (querying the database instead of using the interface). The tell: the test breaks when you refactor but behavior hasn't changed.
- **Tautological**: the assertion recomputes the expected value the way the code does (`expect(add(a, b)).toBe(a + b)`, a snapshot derived by hand the same way, a constant asserted equal to itself), so it passes by construction and can never disagree with the code. Expected values must come from an independent source of truth: a known-good literal, a worked example, the spec.
- **Horizontal slicing**: writing all tests first, then all implementation. Bulk tests verify _imagined_ behavior: you test the _shape_ of things rather than user-facing behavior, the tests go insensitive to real changes, and you commit to test structure before understanding the implementation. Work in **vertical slices** instead: one test → one implementation → repeat, each test a **tracer bullet** that responds to what the last cycle taught you.

## Rules of the loop

- **Red before green.** Write the failing test first, then only enough code to pass it. Don't anticipate future tests or add speculative features.
- **One slice at a time.** One seam, one test, one minimal implementation per cycle.
- **Refactoring is not part of the loop.** It belongs to the review stage (see the `code-review` skill), not the red → green implementation cycle.

---

## ForgeFin adaptation (overrides the above where they conflict)

- **Glossary is `CONTEXT.md`**, not `GLOSSARY.md`. ADRs live in `docs/adr/`.
- **Tests exist only in `src-tauri`** (`cargo test -p forgefin`). Never write tests for `src/pages/**` (Leptos CSR cannot run in a host test process — see `docs/adr/0001-automated-coverage-boundary.md`).
- **Seams**: Tauri command functions in `src-tauri/src/commands/` and the data layer in `src-tauri/src/db/`. Prefer in-memory SQLite via `db::test_db()` over mocks; real SQL is the point of these tests.
- **Blocked until `TODO.md` `Phase 0.0` is done.** Without `[dev-dependencies]`, a `Makefile` `test` target and `db::test_db()`, test-first work is unavailable — say so instead of silently skipping the red step.
- Money assertions use `rust_decimal`: compare against independent literals from the spec (e.g. `dec!(1234.56)`), never recompute the expected value the way the implementation does.
