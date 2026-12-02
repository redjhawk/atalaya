# Technical specification: the locator's permissions granted by the agent

Functional specification: `functional.md` (this folder). Origin: issue #82. Use case:
`docs/use-cases/agent-permissions/`. Test cases: the `testcases.md` of the change folder `docs/changes/*-issue-82-*`.
No new ADR: this adds one permission to an existing mechanism.

## Where

`agent/module/lib/agent.sh`, POSIX sh (mksh on the device, with toybox `sed` and `grep`):

- `LOCATOR_PERMISSIONS` gains `android.permission.ACTIVITY_RECOGNITION`.
- `wanted_permissions <state>` reads the `requested permissions:` section of `dumpsys package <locator>`.
  - The section runs to the next line with a colon.
  - It prints the permissions of `LOCATOR_PERMISSIONS` listed there.
  - Without that section (state unreadable), it prints all of them (FR-AGENTPERM-004).
- `check_once` reads `dumpsys package` once per cycle. It passes the wanted permissions to `permissions_missing`
  (checked against the `<permission>: granted=true` lines) and to `apply_permissions`.

A quiet cycle still runs `pm path`, `dumpsys package` and `pidof`, and writes nothing.

## Tests

`agent/tests/run.sh`, with a fake `dumpsys` that prints the reference device's layout: the declared, requested,
install and runtime sections. Run with `sh` and `busybox sh`; `shellcheck -x` in CI.
