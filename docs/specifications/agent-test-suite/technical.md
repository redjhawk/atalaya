# Technical specification: agent test suite under `sh` and `busybox sh`

Issue #215 (part of #214). Functional: `functional.md`. Test cases: `docs/changes/2026-12-24-1011-issue-215-214-ejecutar-los-falsos-de-los-tests-de/testcases.md`.

Component: `agent` only. No API, no contract file (`contract.md` not needed: nothing is shared across components).

## Tiers

- Module (`agent/module/`, `agent/build.sh`): not affected (FR-AGENTTEST-008).
- Test suite (`agent/tests/run.sh`): changed.
- Documentation (`agent/README.md`): changed.
- Server, locator, database, migrations, API: not affected, no agent code touches them.

## Cause

1. `busybox sh` looks up a command as function, then busybox applet, then `PATH`. The fakes in `$WORK/bin` are found only through `PATH`, so the applet `pidof` (and any other applet) shadows the fake.
2. `grep -r --include` is not accepted by busybox `grep`. It fails with status 2 and empty output, and `$(...)` captures only the empty output, so both scope checks pass without checking anything.

## Design

### TS-AGENTTEST-001 — fakes win in every shell (FR-AGENTTEST-001, 002, 003)

In `setup()` of `agent/tests/run.sh`, after the fakes are written and `PATH` is set, define one shell function per file in `$WORK/bin`:

```sh
for fake in "$WORK"/bin/*; do
    cmd=${fake##*/}
    eval "$cmd() { \"\$WORK/bin/$cmd\" \"\$@\"; }"
done
```

- A function takes precedence over applets and `PATH` in dash and in `busybox sh` (with or without standalone applets). The module is sourced into the same shell (`. "$module/lib/agent.sh"`), so it sees the functions, also inside `$(...)`.
- The loop reads the directory, so a new fake written in the existing loop (or a new heredoc like `am`) needs no registration (FR-AGENTTEST-003).
- `setup` runs once per test and redefines the functions with the new `$WORK`; the body expands `$WORK` at call time, so the function never points to a removed directory. `PATH` stays set as a second line of defence for child processes.
- No change in the fakes' content. Names taken from file names are fixed fake names (`pm am pidof getprop dumpsys`), never external input.
- Risk: a module script run as a child process (`sh file`) would not inherit functions. The suite today only sources and calls functions of `lib/agent.sh`; the code stage checks with a search that no test runs a module script as a child. If one does, it relies on `PATH` as before.

### TS-AGENTTEST-002 — scope checks that fail on tool errors (FR-AGENTTEST-004 to 007)

Replace the two `grep -r --include` checks with a helper `scan <i|""> <ERE> <find tests...>`:

- Lists the module files with `find "$module" -type f \( <tests> \)` into a temporary file (`mktemp`), so the loop reads it by redirection and keeps variables in the main shell (no pipe).
- Runs one `grep -qE` (or `-qiE`) per file, with only options busybox supports, and branches on the exit status: `0` adds the file to the hits, `1` is clean, anything else adds `grep failed on <file>`.
- A `find` failure or an empty file list also produces a non-empty result, so the check fails (FR-AGENTTEST-006).
- Prints the hits; each check compares them with `""` through the existing `check`.
- Network check: files `*.sh` and `*.prop`, pattern `(^|[^[:alnum:]_])(curl|wget|nc|ncat|socat|telnet)([^[:alnum:]_]|$)|https?://`. Explicit boundaries replace `\b`, which is a GNU extension. `incense`, `function`, `snc` do not match (TC-012).
- Capture check: files `*.sh` only, case-insensitive, pattern `screencap|screenrecord|camera|audio|record|sms|mmssms|content query` (same terms as today).
- Recursion into `lib/` and `META-INF` is kept by `find`; a non-`.sh`, non-`.prop` file is ignored as today (TC-016).
- Concurrency/state: the temporary list is removed after each scan; nothing else is written.

### TS-AGENTTEST-003 — documentation (FR-AGENTTEST-009)

`agent/README.md`, "Commands" (the tests section): give both commands from the repository root and add a sentence: the suite runs with `sh` and with `busybox sh`; the fakes also work with a busybox with standalone applets, because the suite calls them through shell functions. Keep the words `busybox sh` and `standalone` (TC-023). The line `tests/run.sh` in the tree may also say "also under busybox sh".

### TS-AGENTTEST-004 — constraints (FR-AGENTTEST-008, 010)

- No file under `agent/module/` and not `agent/build.sh` changes.
- `shellcheck -x -s sh agent/tests/run.sh` must be clean: no bashisms; the `eval` carries a `# shellcheck disable=` only if shellcheck reports it, with the reason.

## Mapping

| TS | FR |
|---|---|
| TS-AGENTTEST-001 | FR-AGENTTEST-001, 002, 003 |
| TS-AGENTTEST-002 | FR-AGENTTEST-004, 005, 006, 007 |
| TS-AGENTTEST-003 | FR-AGENTTEST-009 |
| TS-AGENTTEST-004 | FR-AGENTTEST-008, 010 |
| TS-AGENTTEST-005 | FR-AGENTTEST-011 |

### TS-AGENTTEST-005 — helper path in this document (FR-AGENTTEST-011, issue #217)

The helper file is `agent/tests/support.sh`; this document names it by that path only. Documentation-only change: no file under `agent/` changes. Checks (TC-001 to TC-004 of issue #217): search this file for the full path and for the old name, and check the file exists in the repository.

## Files to change

- `agent/tests/run.sh` (calls `use_fakes_as_functions` in `setup()`, the scope checks).
- `agent/tests/support.sh` (sourced by `run.sh`): `use_fakes_as_functions`, `scan`, `network_hits`, `capture_hits`. The function body holds the fake's full path, expanded when `setup` defines it; each `setup` redefines it with the new `$WORK`.
- `agent/README.md` (tests section).

## Tests per TC

The suite is the test; there is no separate test file, and the locked pattern of test files does not apply to shell.

| TC | Implemented by |
|---|---|
| TC-001, 002, 020 | running `agent/tests/run.sh` under both shells; scope checks named in the suite output |
| TC-003, 004, 005 | existing tests "same APK and running: no pm grant and no start", "an undeclared permission does not count as missing" and the stopped/running pairs in `run.sh`, which pass because of TS-AGENTTEST-001 |
| TC-006, 007, 008 | `setup()` function loop; the verification runs a temporary copy of `run.sh` with an extra fake |
| TC-009 to 019, 021 | verification runs of the suite against a temporary copy of the module with a planted offender, or a stub `grep` in `PATH` (the module under `agent/module/` is never edited) |
| TC-022 | diff gate over `agent/module/` and `agent/build.sh` |
| TC-023 | search in `agent/README.md` |
| TC-024 | `shellcheck -x -s sh agent/tests/run.sh` |

## Manual follow-ups

- The code stages may edit only `src/**` and `tests/**` as listed; `agent/tests/run.sh` and `agent/README.md` are under the agent component root. If the pipeline refuses the paths, a human applies TS-AGENTTEST-001 to 003. No CI or dependency change is needed.
- Note on TC-018: busybox `sh` runs its `grep` applet before a stub in `PATH`. To make the stub honoured, the verification may define a `grep` function in the shell that runs the suite copy. This is test tooling, not a change to the suite.

## Refactoring

None. Migrations and data deletion: none.
