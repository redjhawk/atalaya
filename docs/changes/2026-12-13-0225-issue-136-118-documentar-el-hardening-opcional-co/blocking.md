# Blocking review findings (round 2)

## R2-01 [spec] `apps/locator/README.md:157`

The new pointer sentence says the FDN hardening 'is described in `docs/OPERATIONS.md`, section 8'. That section does not exist: OPERATIONS.md ends at '## 7. Pruebas sin red', and this PR still does not touch docs/OPERATIONS.md. Blocking finding R1-01 (FR-FDN-001..010 require the FDN section in OPERATIONS.md) is unfixed, and the README now points to a missing section. Fix: add '## 8.' with the FDN hardening to docs/OPERATIONS.md (a human edit, because it is outside the code stages' paths). If that cannot land in this PR, the pointer should not name a section that does not exist.

Triage: Verified: docs/OPERATIONS.md has sections 0-7 only, yet apps/locator/README.md:157-158 points to 'docs/OPERATIONS.md, section 8'. The FDN section required by FR-FDN-001..010 is still missing, and the README references a section that does not exist.

