# Blocking review findings (round 1)

## R1-01 [spec] `docs/changes/2026-12-13-0225-issue-136-118-documentar-el-hardening-opcional-co/no-feature-path.md:3`

Issue #136 outcome: '`docs/OPERATIONS.md` describe la activación manual, una sola vez, de Fixed Dialing Numbers en la SIM con PIN2'. FR-FDN-001..010 all require a section in docs/OPERATIONS.md. Evidence: `git diff origin/main...HEAD --stat` lists no change to docs/OPERATIONS.md; the PR only adds specs, use cases, glossary and factory files, while this file claims 'This change only adds a section to docs/OPERATIONS.md'. TC-001..TC-010, TC-012 and TC-013 all fail. Fix: add the `## 8. Hardening opcional: marcación fija (FDN)` section (intro, Activar, Comprobar, Desactivar) as described in technical.md, using only `<…>` placeholders.

Triage: Verified: `git diff origin/main...HEAD --stat` shows no change to docs/OPERATIONS.md, yet the issue's only outcome and FR-FDN-001..010 require the FDN section there. The requirement is unmet. Note: docs/OPERATIONS.md is outside the code stages' editable paths, so a human may have to apply this edit.

## R1-02 [spec] `docs/specifications/fdn-hardening/technical.md:42`

technical.md lists `apps/locator/README.md` as a file to change (pointer sentence to OPERATIONS.md section 8), which is within the editable paths of this stage, yet the diff does not touch it. It also contradicts TC-011 ('No file under ... apps/locator/ ... changes') and FR exclusions ('Cambios de código en cualquier componente' — a README is not code, but TC-011 forbids any file). Fix: either drop the README edit from technical.md to match TC-011, or amend TC-011; then make the diff match.

Triage: technical.md:41-43 requires a pointer sentence in apps/locator/README.md, which is an editable path, but the diff does not touch it. That contract is unmet. The conflict with TC-011 is real, but TC-011 is a manual checklist item, and the technical spec explicitly names the README as the single allowed edit under a component root.

