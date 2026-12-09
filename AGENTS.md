# ForgeFin Agent Rules

## Project

ForgeFin is a desktop-first financial management application.

**Target Users:**
- Accountants
- Financial Managers
- Auditors
- CFOs

**Technology Stack:**
- Rust 1.x
- Tauri 2.x
- Leptos 0.8
- Tailwind CSS v4
- SQLite

ForgeFin is a professional business application.

**It is NOT:**
- a marketing website
- a landing page
- a portfolio website
- a social application

---

## Directory Rules

Pages MUST be stored in:
`src/pages/`

**Examples:**
- `src/pages/dashboard.rs`
- `src/pages/voucher.rs`
- `src/pages/general_ledger.rs`

Reusable UI components MUST be stored in:
`src/components/`

**Examples:**
- `src/components/layout/`
- `src/components/table/`
- `src/components/form/`
- `src/components/charts/`

Do not place reusable components directly inside page files.

---

## Changelog Rules

Feature changelog files are stored in `docs/changelogs/`.

Naming convention: `YYYYMMDD_feature_name.md` (date first, then feature name).

Example: `20260806_pubacc_contact_assign.md`

---

## Workflow Rules (SDD)

The working process is documented in `docs/sdd-quickstart.md`. Read it before starting a feature.

Each stage has exactly one authoritative document:

- Domain terms: `CONTEXT.md` (never introduce `GLOSSARY.md`)
- Acceptance criteria: `docs/spec/<block>/<feature>.md`, one checkable list per feature — the only authority for feature acceptance
- Tickets: checkboxes in `TODO.md`, each declaring its blocking ticket; acceptance criteria and tickets map roughly 1:1
- Automated tests: `src-tauri` only (`cargo test -p forgefin`); UI is verified by hand against the spec
- Delivered work: `docs/changelogs/YYYYMMDD_<feature>.md` (naming per Changelog Rules)

Specs are split by **deliverable feature**, never by business block. The business block is only the directory that groups specs:

| Block | Spec directory | Covers |
|---|---|---|
| System & company | `docs/spec/system/` | companies/ledgers, users & permissions, backup/restore, settings |
| Master data | `docs/spec/master-data/` | chart of accounts, contacts, fee rates |
| Vouchers | `docs/spec/voucher/` | voucher entry, query, audit/un-audit, printing |
| Raw data | `docs/spec/raw-data/` | source types, dynamic fields, imports, data summary |
| Funds & reconciliation | `docs/spec/banking/` | bank flows, order flows, auto/manual reconciliation |
| Reporting | `docs/spec/reporting/` | general ledger, account balances, detail ledger, trial balance, statements, export |

A block-level description (scope, boundaries, invariants shared by all its features) lives in `docs/analysis/<block>-domain.md` — for reporting that is `docs/analysis/reporting-domain.md`. Block documents never carry acceptance criteria.

Phase-level `docs/plan/phase*_acceptance.md` files are summaries only — never define feature acceptance there.

**Phase 0.0 prerequisite:** until the `Phase 0.0` tickets in `TODO.md` are done (dev-dependencies, `make test`, `db::test_db()`), test-first work is unavailable — treat it as unavailable rather than silently skipping it, and no feature may claim test coverage.

### Feature Delivery Steps

Follow these six steps in order for every feature:

1. **Align** — Run `grill-with-docs`: interrogate the request until vague wording becomes precise terms, and write each newly resolved term into `CONTEXT.md` immediately (never batch terms up).
2. **Specify** — Run `to-spec`: create `docs/spec/<block>/<feature>.md` containing goal, scope, a **checkable acceptance-criteria list**, and an explicit "out of scope" section.
3. **Slice into tickets** — Run `to-tickets`: add checkboxes to `TODO.md`, each declaring which ticket blocks it.
4. **Build** — Run `tdd` (on `src-tauri` only) and `implement` to work through the tickets test-first: write the failing test first, then the implementation. Run `cargo check` at every step.
5. **Review** — Run `code-review` on both axes: Standards (does it obey the rules in this file: no ORM, `rust_decimal`, semantic tokens, camelCase command args, `src/pages/` placement) and Spec (does it satisfy the acceptance criteria in `docs/spec/<block>/<feature>.md`).
6. **Close out** — `cargo fmt` and `cargo check` must pass, then tick `[x]` in `TODO.md` and write the changelog file named per the Changelog Rules.

---

## Required Skills

The following skills must be applied based on the task type.

| Task Type | Required Skills | Purpose |
|------------|------------|------------|
| Feature Alignment | grill-with-docs, domain-modeling | Interrogate the request and pin terminology into `CONTEXT.md` |
| Feature Specification | to-spec | Produce `docs/spec/<block>/<feature>.md` with a checkable acceptance-criteria list |
| Ticket Breakdown | to-tickets | Slice a spec into `TODO.md` checkboxes with blocking edges |
| Feature Implementation | implement, tdd | Build tickets test-first on `src-tauri`, then close out |
| Code Review / Closeout | code-review | Two-axis review: `AGENTS.md` standards and the spec's acceptance criteria |
| New Page Generation | forgefin-page-generator | Generates complete pages following ForgeFin standards |
| UI Modification / Review | forgefin-ui-principles, forgefin-theme-system | Maintain visual consistency, information density, and theme compatibility |
| Layout Design | forgefin-layout-patterns, forgefin-ui-principles | Apply standard ForgeFin page structures and navigation patterns |
| Financial Logic / UI | forgefin-financial-workflows, forgefin-ui-principles | Implement accounting workflows and financial user experiences |
| Theme / Styling | forgefin-theme-system | Manage design tokens, themes, colors, and density modes |
| Flowchart / Diagram | mermaid-diagrams | Author Mermaid flowcharts, sequence, class, ERD, C4 and architecture diagrams (syntax reference: `references/flowcharts.md`) |
| Markdown with Diagrams | markdown-mermaid-writing | House style for docs that embed diagrams: rendering/version checks, accessibility, and document templates |

---

## Financial Application Rules

- All monetary values must use precise decimal handling (`rust_decimal` recommended)
- Date handling must be consistent and timezone-aware (`chrono` or `time` crate)
- Financial operations (vouchers, journals, postings) must include proper audit trail considerations
- All amounts should respect configured decimal precision (usually 2 decimals)
- Sensitive actions must include confirmation dialogs or permission checks
- Reports and ledgers must support data export (Excel recommended)
- Numbers, currencies, and percentages must follow consistent formatting across the application

---

## Theme System Rules

The single source of truth for all UI work is `docs/uidesign/DESIGN.md` together with `docs/uidesign/tokens.css` and the baseline page `docs/uidesign/bank-flow.html`. Read it before any page, component, or theme change.

All visual rules — semantic tokens, dark-mode overrides, typography and numbers, spacing/radius, page skeleton and navigation, component specs, status-color mapping, footer statistics, and the pre-submit checklist — are defined there and are not repeated in this file.

If this file ever appears to disagree with `DESIGN.md` about UI, `DESIGN.md` wins.

---

## Coding Rules

Follow existing project patterns and Rust/Leptos best practices.

**Prefer:**
- Small, focused, reusable components
- Clear, descriptive naming conventions
- Strong typing and proper error handling
- Server Functions (`#[server]`) for backend logic

**Rust & Leptos Best Practices:**
- Use `Signal` / `Resource` for state management
- Prefer `Result<T, E>` with proper user-facing error messages
- Avoid `unwrap()` / `expect()` in production code
- All forms should use consistent validation patterns
- Financial calculations must use precise decimal types
- Components should be as pure as possible with minimal side effects
- **No ORM** — use `rusqlite` directly with raw SQL. Keep the data layer simple and explicit
- **Tauri 2 command args use camelCase** — `#[tauri::command]` auto-converts Rust snake_case params to camelCase JSON keys. Frontend `invoke` calls must use camelCase keys (e.g. `companyId` not `company_id`)

**Avoid:**
- Large-scale refactoring unless explicitly requested
- Unnecessary new dependencies
- Rewriting unrelated files
- Inline complex business logic in UI components

---

## Completion Criteria

Before considering a task complete:
```sh 
cargo fmt
cargo check
```

Both commands must succeed.

**If `cargo check` fails:**
The task is NOT complete.

---

## Definition of Done

A task is considered complete only when **all** of the following are satisfied:

- Feature is fully implemented and functional
- UI follows ForgeFin design principles and visual standards
- Files are placed in the correct directories
- Code follows the project's naming and architectural patterns
- `cargo fmt` passes
- `cargo check` passes
- No new warnings introduced (where reasonably avoidable)

If any item above fails, the task is **not complete**.


