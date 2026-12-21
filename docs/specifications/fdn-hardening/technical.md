# Technical specification: optional FDN hardening

Origin: issue #136 (part of #118). Functional spec: `functional.md`.

## Summary

Documentation only. One new section in `docs/OPERATIONS.md`. No code, schema, API or dependency changes.

## Tiers

| Tier | Status |
|---|---|
| server (Rust, SQLite, migrations) | not affected: FDN is never managed or reported by the server |
| panel | not affected: the panel shows no FDN state |
| locator (Kotlin) | documentation pointer only in `apps/locator/README.md`; no code change; also the existing status line «Conexión de comandos: conectada» is cited as a check |
| agent (Magisk) | not affected |
| API contract | none exists; no endpoint changes; no `contract.md` needed (single document, no cross-component contract) |

No persistence, migration, concurrency, error handling or compatibility concern. No refactoring.

## Design

Add one section to `docs/OPERATIONS.md`, in Spanish, as a new numbered `##` heading after `## 7. Pruebas sin red`
(so existing section numbers and links stay unchanged), titled `## 8. Hardening opcional: marcación fija (FDN)`. The
section contains, in this order:

1. Intro: optional; what FDN does and why it survives moving the SIM; extra and independent layer; not managed remotely
   (FR-FDN-001 to 004).
2. `### Activar (una sola vez, a mano)`: warning on PIN2/PUK2, numbered steps (add allowed numbers first, then enable with
   `<PIN2>`), which numbers to add, warning that unlisted calls/SMS do not go out, note on menu names and SIM/operator
   support (FR-FDN-005 to 007).
3. `### Comprobar`: three checks, no emergency number (FR-FDN-008).
4. `### Desactivar`: same menu with `<PIN2>`, by hand (FR-FDN-009, 004).

All numbers and codes use `<…>` placeholders such as `<número permitido>`, `<PIN2>`, `<PUK2>` (FR-FDN-010). No digit runs of
7 or more. Numbered-list markers are the only digits besides the Android/menu text.

## Files to change

- `docs/OPERATIONS.md` (new section only; other sections untouched).
- `apps/locator/README.md` (locator component): after the paragraph ending at line 157 («`docs/OPERATIONS.md`, section
  2.»), add one sentence: optional FDN hardening of the SIM, done by hand and not managed by the locator, is described in
  `docs/OPERATIONS.md`, section 8. This is the only edit under a component root; no code changes.

Manual follow-up: the code stages may edit only `src/**` and `tests/**`, so the edits to `docs/OPERATIONS.md` and
`apps/locator/README.md` fall outside them. A human (or the pipeline step that owns documentation) applies them. If the
table of contents at the top of `docs/OPERATIONS.md` lists sections, add the new entry.

## Tests

No automated test files exist for this change: the repository has no documentation test runner, and any test file outside
`src/**` and `tests/**` could not be written by the code stages. The test cases are content checks on
`docs/OPERATIONS.md`, performed by the review stage as a checklist against `testcases.md`:

| TC | Implemented by |
|---|---|
| TC-001 to TC-010 | review checklist on the FDN section of `docs/OPERATIONS.md`; TC-010 as a search with the listed patterns |
| TC-011 | review of the diff against `main` (only docs paths changed) |
| TC-012 | review of the diff: no other line of `docs/OPERATIONS.md` changes |
| TC-013 | reviewer walkthrough |

## Technical IDs

| TS | Maps to | Statement |
|---|---|---|
| TS-FDN-001 | FR-FDN-001, 002, 003, 004 | New `## 8.` section at the end of `docs/OPERATIONS.md`, with the intro paragraphs; «opcional» in the heading. |
| TS-FDN-002 | FR-FDN-005, 006, 007 | `### Activar` subsection with warnings and numbered steps; add-numbers step before enable step. |
| TS-FDN-003 | FR-FDN-008 | `### Comprobar` subsection with the three checks and the literal «Conexión de comandos: conectada». |
| TS-FDN-004 | FR-FDN-009, 004 | `### Desactivar` subsection, by hand with `<PIN2>`. |
| TS-FDN-005 | FR-FDN-010 | Only `<…>` placeholders; no real numbers or codes. |
| TS-FDN-006 | FR-FDN-001 to 010 | No file other than `docs/OPERATIONS.md` (and factory/spec docs) changes. |
