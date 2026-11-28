Category: base-branch

# Tests stage blocked: prerequisite #12 is not in the base branch

The technical specification (`docs/specifications/location-map/technical.md`, "Prerequisite: #12 merged
first", manual follow-up 1) requires this stage to stop when the branch does not contain #12's work.
After the factory merged `origin/main` (`1a0d0c4`) into `ai-dev/issue-14`, none of these exist:

- `server/migrations/20261128000000_devices_and_fixes.sql` (the `devices` and `fixes` tables; `server/migrations/` holds only `.gitkeep`)
- `server/src/telemetry.rs` (`POST /telemetry/{device}`, the only way the test cases store fixes)
- `server/src/devices.rs` (enrolment and revocation)
- `server/src/cli.rs` (the enrolment CLI the tests use to enrol and revoke `dev-a` and `dev-b`)
- `server/tests/common/mod.rs` (the helpers `Db`, `Cli`, `ServerProcess`, `free_port`, `request`,
  `send`, `post_fix`, `FP_A`, `FP_B`, `FP_F`, `HEADER`)

`server/src/` contains only `config.rs`, `lib.rs` and `main.rs`, and `server/tests/` only `config.rs` and
`health.rs`. Every case from TC-002 to TC-026 enrols devices and sends fixes through #12's interfaces.
The specification forbids re-creating #12's tables, CLI or route in this change, and stubbing them here
would conflict with #12 when it merges.

## What unblocks it

Merge #12 (branch `ai-dev/issue-12`, PR #36) into `main`, then run the factory again for #14. The tests
stage merges `origin/main` into this branch before it starts and will then find the prerequisite.

No test files were written in this run.

## Attempt 2

Unchanged: `origin/main` is still `1a0d0c4` and does not contain #12. The `gate_red` failure
("no test file changed") is the expected consequence of this block, not a defect to fix in the tests:
writing tests now would mean re-creating #12's tables, CLI, route and test helpers, which the
technical specification forbids. The tests stage has no `blocked.md` path in the pipeline, so the
owner has to merge PR #36 into `main` and run the factory again for #14 from the `tests` stage.
