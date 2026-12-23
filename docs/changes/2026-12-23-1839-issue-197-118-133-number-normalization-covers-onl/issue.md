# Issue #197 [#118 › #133] Number normalization covers only six regions and one national length each

**Problem:** `NUMBERING` in `apps/locator/app/src/main/java/com/jorge/locator/calls/PhoneNumbers.kt:6` knows only six regions with a fixed national length.

**Suggested work:** add a phone-number library (human adds the `libs.versions.toml` entry) or restrict accepted regions on the server and document it; add tests for an unsupported region and variable-length national numbers.

**If left as is:** With a policy whose default_region is outside ES/FR/PT/GB/US/CA, or with valid national numbers of non-standard length (e.g. some GB numbers), every national number has no normalized form and all such calls are blocked while the restriction is active, including allowed contacts.

Part of #133. From review finding R1-02 on #195 (`docs/changes/2026-12-23-1606-issue-133-118-filtrar-llamadas-con-lista-blanca-l/followups.md`).

## Comments by trusted authors

### redjhawk at 2026-12-23T21:24:36Z

#133 ya está en `main` (PR #195 mergeado). Puedes seguir.

### redjhawk at 2026-12-23T21:31:21Z

Además, `libphonenumber` ya está en `main` (PR #210) si la normalización de números quiere usarla en lugar de la tabla de regiones.

