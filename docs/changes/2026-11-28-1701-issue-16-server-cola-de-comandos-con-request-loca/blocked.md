Category: prerequisite

# Tests stage blocked: #12 is not merged

The technical specification (`docs/specifications/command-queue/technical.md`, "Prerequisite: #12
merged first" and manual follow-up 1) requires PR #36 (issue #12, branch `ai-dev/issue-12`) to be
merged into `main`, and `main` into `ai-dev/issue-16`, before this stage. It is not:

- `origin/main` is at `1a0d0c4` and has no #12 commits; `origin/ai-dev/issue-12` is still open.
- `server/migrations/` is empty: there is no `devices` table for the `commands.device_id` foreign key.
- `server/src/` has no `telemetry.rs`, no `DeviceState`, no fingerprint check and no `device add` /
  `device revoke` CLI; `device_router` still takes only the pool.
- `server/tests/common/mod.rs` (`Db`, `Cli::enrol`, `Cli::revoke`, `RunningServer`, `send`, `FP_A`,
  `FP_B`, `HEADER`, `now_ms`) does not exist.

Every test case needs it: TC-001–TC-029 enrol devices through #12's enrolment interface, TC-003 and
TC-024 (e) revoke one, and TC-024–TC-026 compare the `401` with the reference response of
`POST /telemetry/{device}`, a #12 route.

Writing the tests now would mean either re-implementing #12 inside this change (duplicating a sensitive,
still-in-review identity change, and conflicting with PR #36 on merge) or locking tests that fail on
compilation instead of on assertions. Neither is acceptable, so no test file was written.

## Attempt 2

The `gate_red` gate failed attempt 1 with "no test file changed". That is expected while the
prerequisite is missing. Nothing has changed since then: local `origin/main` is still `1a0d0c4`, and
`origin/ai-dev/issue-12` (head `fb35649`, PR #36) is still not merged. This run could not fetch, so a
newer remote state was not checked. The issue itself lists "Blocked by #12". No tests were written,
and none will be until #12 is merged. This stop needs the owner. The factory acts on `blocked.md` only in the implementation stage
(`.factory/core/bin/factory.sh`, around line 389). In the tests stage this report therefore shows up as
a failed `gate_red`. Retrying the stage or running a repair will not fix it.

## What unblocks it

1. The owner reviews and merges PR #36 into `main`.
2. Run the factory again on #16 at the `tests` stage: `prepare_tests` merges `origin/main` into this
   branch, and the tests are then written against the merged #12 names.
