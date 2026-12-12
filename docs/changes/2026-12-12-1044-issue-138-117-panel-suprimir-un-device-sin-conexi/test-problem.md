# Locked tests that this stage cannot satisfy

Tests: `server/tests/device_deletion_readme.rs`
- `tc_029_operations_says_deletion_does_not_revoke_the_cloudflare_certificate`
- `tc_029_operations_lists_the_manual_revocation_steps`

Both read `docs/OPERATIONS.md` and expect a «Retirar un device» section (FR-DELETE-027). That file is outside the paths
the code stages may edit (`server/src/**`, `server/tests/**`, `server/migrations/**`, `server/static/**`,
`server/README.md`), so no implementation in this stage can make them pass. The technical specification
("Manual follow-up") already assigns that section to a human.

Every other test of the suite passes with the implementation in this stage (fmt and clippy clean).

What is needed: either add to `docs/OPERATIONS.md` a section `## Retirar un device` (in Spanish) saying that suprimir
a device in the panel does not revoke its certificate in Cloudflare, with the manual steps as a list (Zero Trust
dashboard → Access → Service auth / mTLS certificates → remove or disable the certificate; or delete the client
certificate of the zone with the Cloudflare API), or allow this stage to edit `docs/OPERATIONS.md`.
