# Technical specification: call-screening role assigned by the agent

Functional specification: `functional.md` (this folder). Origin: issue #134 (parent #118), on #133. Use cases:
`docs/use-cases/agent-call-screening-role/`. Test cases: `testcases.md` of the change folder
`docs/changes/*-issue-134-*`. No new ADR: one more check in the existing watchdog cycle. **Privileged Magisk change:
human review required.**

## Tiers

- Agent (`agent/`): affected, the whole change.
- Server and locator: not affected (the locator already declares the screening service, #133). No API, no contract, no
  schema, no migration, no data deleted. No new dependency.
- Rollback: revert the module version; the role stays wherever it was, nothing else is persisted except the marker
  file below.

## Design

`agent/module/lib/agent.sh`, POSIX sh, as root.

New constants:

- `CALL_SCREENING_ROLE=android.app.role.CALL_SCREENING` (fixed, not configurable: FR-AGENTROLE-009).
- `ROLE_FAILED_FILE=${ROLE_FAILED_FILE:-$ATALAYA_DIR/role-failed}`: holds the APK path for which the last assignment
  failure was logged.

New functions:

- `role_held`: `cmd role get-role-holders --user 0 "$CALL_SCREENING_ROLE" 2>/dev/null | grep -qx "$LOCATOR_PACKAGE"`.
  A non-zero exit of `cmd`, empty output or another holder all give false, so an unreadable state is assigned as if
  missing (FR-AGENTROLE-006). The holders are matched as whole lines; the output is never logged.
- `ensure_role <apk>`:
  1. `role_held && return 0` (silent, FR-AGENTROLE-002).
  2. `cmd role add-role-holder --user 0 "$CALL_SCREENING_ROLE" "$LOCATOR_PACKAGE" >/dev/null 2>&1`: on success, `rm -f
     "$ROLE_FAILED_FILE"` and `log "call screening role assigned"`.
  3. On failure: if `$ROLE_FAILED_FILE` does not hold `<apk>` (read with `cat`, compared as a string), write `<apk>`
     to it and `log "call screening role failed"`. It always returns 0, so a failure never aborts the cycle
     (FR-AGENTROLE-007). Retried every cycle because step 1 is repeated.
  `check_once` runs in a command substitution, so the once-per-APK marker must be a file, not a variable.

Change in `check_once`: after `apply_permissions` and before `locator_running || start_locator`, call `ensure_role
"$apk"`. It runs only past the "not installed" branch, so a locator absent without stash never reaches it
(FR-AGENTROLE-008), and a locator reinstalled from the stash in the same cycle does (FR-AGENTROLE-001). Because it runs
every cycle with no `applied` condition, the first cycle after boot (`applied=""`), an update, and a role lost between
cycles (FR-AGENTROLE-003/004/005) are all covered with no extra state. The header comment of `agent.sh` lists the
role as one more thing the agent does.

Concurrency: one watchdog loop, no concurrency. A quiet cycle adds one `cmd role get-role-holders` call and writes
nothing. Compatibility: `cmd role` exists on Android 14 (reference device); on a locator older than #133 the add
fails and is logged once per APK path.

Privacy/scope: the agent only touches `CALL_SCREENING_ROLE` and `LOCATOR_PACKAGE`; log lines are fixed strings.

## README

`agent/README.md`: add the role to "What it does today" and "Contract with the locator" (every cycle, including a quiet
one, reads the holder; log strings `call screening role assigned` / `call screening role failed`), and two steps to the
manual checklist (FR-AGENTROLE-010). Keep the FR-AGENTPERM statement that `READ_CONTACTS` is granted by hand.

## Tests

`agent/tests/run.sh` (run under `sh` and `busybox sh`; `shellcheck -x -s sh`):

- New fake `cmd` in the fake `PATH`: records `cmd $*` in `$WORK/calls`; for `role get-role-holders` prints the content
  of `$WORK/role_holder` (exit 1 when `$WORK/role_read_fails` exists); for `role add-role-holder` exits 1 when
  `$WORK/role_add_fails` exists, otherwise writes the package (last argument) to `$WORK/role_holder`. Existing cases
  that expect a silent quiet cycle set `role_holder` to the locator in their setup.
- `agent.sh` is run with `ROLE_FAILED_FILE` under `$WORK`.

## Files to change

- `agent/module/lib/agent.sh`
- `agent/README.md`
- `agent/tests/run.sh`

## Requirements and tests

| TS | FR | Implementation | Test cases (all in `agent/tests/run.sh`) |
|---|---|---|---|
| TS-AGENTROLE-001 | FR-AGENTROLE-001, 003, 004, 005 | `ensure_role` called every cycle in `check_once` | TC-001, 003, 004, 005, 011, 014 |
| TS-AGENTROLE-002 | FR-AGENTROLE-002 | `role_held` short-circuit, no log | TC-002, 014 |
| TS-AGENTROLE-003 | FR-AGENTROLE-006 | read failure or empty output = not held | TC-006 |
| TS-AGENTROLE-004 | FR-AGENTROLE-007 | `ROLE_FAILED_FILE` marker per APK path, return 0 | TC-007, 008, 009 |
| TS-AGENTROLE-005 | FR-AGENTROLE-008 | call sits after the not-installed return | TC-010, 011 |
| TS-AGENTROLE-006 | FR-AGENTROLE-009 | fixed role constant and fixed log strings | TC-012, 013 |
| TS-AGENTROLE-007 | FR-AGENTROLE-010 | README text | TC-015; TC-016 manual, on the device |

TC-015 is a `grep` of `agent/README.md` inside `run.sh`. TC-016 is manual and is not run by the pipeline.
