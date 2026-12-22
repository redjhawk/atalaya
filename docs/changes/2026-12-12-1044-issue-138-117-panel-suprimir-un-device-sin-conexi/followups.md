# Follow-ups of #138

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-02 Document «Retirar un device» in docs/OPERATIONS.md

Issue: https://github.com/redjhawk/atalaya/issues/180

**Problem:** FR-DELETE-026/027 and TS-DELETE-008 require `docs/OPERATIONS.md` to have a «Retirar un device» section saying that deletion does not revoke the certificate at the CA. Issue #138 did not add it (path outside the code stages).

**Work:** add the section as described in `docs/specifications/device-deletion/technical.md` §Documentation (around line 155), then check TC-029.

**If left as is:** Operators get no documentation that deleting a device does not revoke its certificate, so a retired phone keeps a valid client certificate and can enrol again. TC-029 stays unmet.

## R1-03 Use `crate::identity::database_unavailable()` in `server/src/device_list.rs:46` instead of

Use `crate::identity::database_unavailable()` in `server/src/device_list.rs:46` instead of building the 503 response inline.

## R1-04 Stamp `created_at` in `server/src/devices.rs:167` through the injectable Clock so enrolmen

Stamp `created_at` in `server/src/devices.rs:167` through the injectable Clock so enrolment, list and deletion share one time source.

## R1-06 Consider merging `routers`/`routers_with_clock` and `panel_router`/`panel_router_with_cloc

Consider merging `routers`/`routers_with_clock` and `panel_router`/`panel_router_with_clock` in `server/src/lib.rs:62` into constructors that take a Clock.
