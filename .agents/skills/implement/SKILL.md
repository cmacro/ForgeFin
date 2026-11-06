---
name: implement
description: "Implement a piece of work described by a spec in docs/spec/ or a ticket in TODO.md, driving the tdd loop at pre-agreed seams and closing out with code-review. Use when the spec and tickets already exist and code is to be written."
disable-model-invocation: true
---

Implement the work described by the user in the spec or tickets.

If the user passes a ticket reference, fetch it from the issue tracker and state its title before starting. If the reference is ambiguous, ask.

Call the Skill tool with "tdd" where possible, at pre-agreed seams.

Run typechecking regularly, single test files regularly, and the full test suite once at the end.

Once done, call the Skill tool with "code-review" to review the work.

Commit your work to the current branch.

---

## ForgeFin adaptation (overrides the above where they conflict)

- **Tickets live in `TODO.md`**, not in a tracker. If the user passes a reference like `1.6`, find that checkbox in `TODO.md` and state its title before starting.
- **Typechecking** = `cargo check`. **Single test** = `cargo test -p forgefin <filter>`. **Full suite** = `cargo test -p forgefin` (front-end pages are never tested — see `docs/adr/0001-automated-coverage-boundary.md`).
- Follow `AGENTS.md` → `Feature Delivery Steps`. Before writing code, confirm `docs/spec/<block>/<feature>.md` exists; if it does not, stop and run `to-spec` first.
- Respect the repo's hard rules while implementing: no ORM, `rusqlite` raw SQL, `rust_decimal` for money, `chrono` for dates, semantic theme tokens only, Tauri command args camelCase on the front end, no `unwrap()`/`expect()` on user input.
- `cargo fmt` and `cargo check` must both pass before you tick the checkbox, write `docs/changelogs/YYYYMMDD_<feature>.md`, and commit. Commit only after `code-review` is done.
