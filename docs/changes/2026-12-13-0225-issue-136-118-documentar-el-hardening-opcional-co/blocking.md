# Blocking review findings (round 3)

## R3-01 [spec] `apps/locator/README.md:158`

Blocking finding R2-01 (and R1-01) is still unfixed. FR-FDN-001..010 require a runbook section for the FDN hardening in docs/OPERATIONS.md. This round only rewords the README so it no longer names 'section 8'. It now says the runbook 'belongs in docs/OPERATIONS.md', but the diff still does not touch docs/OPERATIONS.md, so the documentation the issue asks for is still missing. The README sentence is accurate now, but it points to content that does not exist. Fix: a human adds the FDN section to docs/OPERATIONS.md, which is outside the code stages' editable paths. Until then this PR does not satisfy the issue.

Triage: docs/OPERATIONS.md has no FDN content (grep finds none), so the runbook the FR-FDN requirements ask for is still missing. The issue is unmet. The section must be added to docs/OPERATIONS.md, which needs a human because it lies outside the code stages' editable paths.

