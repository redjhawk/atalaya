# Test cases: issue #215 (agent test suite under `sh` and `busybox sh`)

Component: `agent`. The suite is `agent/tests/run.sh`; the cases below are proven by that suite itself, by running it
under both shells, and by gate commands. No test code outside the agent suite. Run everything from the repository root.

Levels: **unit** = a test inside `run.sh` with fakes; **integration** = running the real suite as a process against a
copy of the module with a planted offender (the module under `agent/module/` is never edited: the planting happens in a
temporary copy); **gate** = a deterministic command.

Shells ("both shells") = `sh` (dash) and `busybox sh`.

| TC | Covers | Level | Given / When / Then | Corner cases |
|---|---|---|---|---|
| TC-001 | FR-AGENTTEST-001, UC-AGENTTEST-001 | integration | Given the repository at the root and the current runner. When `sh agent/tests/run.sh` runs. Then the last line is `<N> tests, 0 failures` and the exit code is `0`. | Exit code checked, not only the text. |
| TC-002 | FR-AGENTTEST-001, UC-AGENTTEST-001 | integration | Given the same. When `busybox sh agent/tests/run.sh` runs. Then the last line is `<N> tests, 0 failures` with the same N as TC-001, and the exit code is `0`. | Same test count in both shells (no test skipped under busybox). |
| TC-003 | FR-AGENTTEST-001, FR-AGENTTEST-002, UC-AGENTTEST-001 | unit | Given a fake `pm` that reports the APK `package:/data/app/locator-1/base.apk`, a fake `pidof` that prints a PID, and a first cycle already applied. When the cycle runs again under `busybox sh`. Then the test "same APK and running: no pm grant and no start" reports `0 0` (no `pm grant`, no `am` call). | The busybox `pidof` applet would answer for the fake; the expected value is the literal `0 0`. |
| TC-004 | FR-AGENTTEST-001, FR-AGENTTEST-002, UC-AGENTTEST-001 | unit | Given a locator that does not declare one permission, same APK, running (fake `pidof`). When the cycle runs under `busybox sh`. Then the test "an undeclared permission does not count as missing" reports `0 0`. | Undeclared permission is not treated as missing. |
| TC-005 | FR-AGENTTEST-002, UC-AGENTTEST-001 | unit | Given a test where the fake `pidof` prints nothing (locator stopped) and another where it prints a PID. When the cycle runs under `busybox sh`. Then the stopped case starts the locator (one `am` call recorded in `$WORK/calls`) and the running case makes no `am` call. | Both answers of the fake are seen, so the system `pidof` cannot satisfy both. |
| TC-006 | FR-AGENTTEST-002, UC-AGENTTEST-001 | integration | Given each fake in `$WORK/bin` (`pm`, `am`, `dumpsys`, `pidof`, `getprop`, and any other the suite defines). When a test runs the module under `busybox sh` and then under `sh`. Then `$WORK/calls` records at least one call for each fake the test relies on, and the system or applet version of those commands is not the one that ran (a fake that returns a marker value is read back by the module). | Covers every faked command, not only `pidof`. |
| TC-007 | FR-AGENTTEST-002, UC-AGENTTEST-001 | integration | Given busybox with standalone applets enabled (`BB_STANDALONE`-like behaviour, e.g. busybox started with its applets taking precedence over `PATH`) and, separately, busybox without them. When the suite runs under `busybox sh` in each configuration the runner supports. Then both runs end with `0 failures` and exit code `0`. | Both busybox configurations. If the runner supports only one, the case is run for that one and the other is covered by TC-006. |
| TC-008 | FR-AGENTTEST-003, UC-AGENTTEST-001 | integration | Given a temporary copy of `run.sh` where a new fake (an unused name, e.g. `fakecmd`, with a marker output) is defined exactly as the existing fakes are and a test calls it from a module function. When that copy runs under `busybox sh`. Then the test sees the fake's marker output and finishes with `0 failures`, with no other line added to the copy. | The new fake is added by the same step as the existing ones; no registration list is edited. |
| TC-009 | FR-AGENTTEST-004, UC-AGENTTEST-002 | integration | Given a temporary copy of the module in which a `*.sh` script has the line `curl https://x`. When `sh agent/tests/run.sh` runs against that copy. Then the line `the module never talks to the network` is reported as failing, `failures` is at least 1 and the exit code is not `0`. | Both a command word and a URL in the same line. |
| TC-010 | FR-AGENTTEST-004, UC-AGENTTEST-002 | integration | Given the same planted copy. When `busybox sh agent/tests/run.sh` runs. Then the same check fails and the exit code is not `0`. | Busybox `grep` without `--include` support: the check must not pass by empty output. |
| TC-011 | FR-AGENTTEST-004, UC-AGENTTEST-002 | integration | Given a copy where, one at a time, a `*.sh` script contains `wget x`, `nc host 1`, `ncat host 1`, `socat x y`, `telnet host`, `http://example.invalid`, or `https://example.invalid`, and another copy where the `.prop` file contains `https://example.invalid`. When the suite runs under both shells. Then in every case the network check fails. | One case per command word and per URL scheme; the `.prop` file is also scanned. |
| TC-012 | FR-AGENTTEST-004, FR-AGENTTEST-007, UC-AGENTTEST-002 | integration | Given a copy where a script contains words that only look like a network command: `incense`, `function`, `snc` (no word boundary). When the suite runs under both shells. Then the network check passes. | Word boundaries: no false positive on substrings. |
| TC-013 | FR-AGENTTEST-005, UC-AGENTTEST-002 | integration | Given a temporary copy of the module in which a `*.sh` script has the line `screencap`. When `sh agent/tests/run.sh` runs against it. Then the line `the module never captures (camera, microphone, screen, messages)` is reported as failing and the exit code is not `0`. | |
| TC-014 | FR-AGENTTEST-005, UC-AGENTTEST-002 | integration | Given the same planted copy. When `busybox sh agent/tests/run.sh` runs. Then the capture check fails and the exit code is not `0`. | Busybox `grep` without `--include` support. |
| TC-015 | FR-AGENTTEST-005, UC-AGENTTEST-002 | integration | Given copies where, one at a time, a `*.sh` script contains `screenrecord`, `camera`, `audio`, `record`, `sms`, `mmssms`, `content query`, and `SCREENCAP` / `Camera` (other case). When the suite runs under both shells. Then the capture check fails in every case. | One case per term; case-insensitive. |
| TC-016 | FR-AGENTTEST-005, UC-AGENTTEST-002 | integration | Given a copy where the offending term is only in a nested file (a script in `lib/`) and another where it is in a non-`.sh` file that is not a `.prop`. When the suite runs under both shells. Then the capture check fails for the nested `lib/*.sh` and passes for the non-`.sh` file. | Recursion into subdirectories; file-type filter is kept. |
| TC-017 | FR-AGENTTEST-006, UC-AGENTTEST-002 | integration | Given a copy of the module where a `*.sh` script is unreadable (mode `000`) and the run is not as root, or, when running as root, a search tool replaced by a stub in `PATH` that prints nothing and exits `2`. When the suite runs under both shells. Then both scope checks fail instead of passing, and the exit code is not `0`. | Empty output caused by an error never counts as clean. |
| TC-018 | FR-AGENTTEST-006, UC-AGENTTEST-002 | integration | Given a stub `grep` first in `PATH` that rejects every option with exit code `2` and empty output (the behaviour of busybox `grep` with `--include`). When the suite runs under both shells. Then both scope checks fail. | The failure of the tool, not the content of the module, fails the check. |
| TC-019 | FR-AGENTTEST-006, UC-AGENTTEST-002 | integration | Given a stub `grep` that exits `1` with empty output (no match, normal case). When the suite runs under both shells. Then the scope checks pass. | Exit `1` (no match) is distinguished from exit `2` (error). |
| TC-020 | FR-AGENTTEST-007, UC-AGENTTEST-002 | integration | Given the module as it is in the repository. When `sh agent/tests/run.sh` and `busybox sh agent/tests/run.sh` run. Then the lines for both scope checks are reported as passing with both shells. | Covered by TC-001 and TC-002 for the totals; this case reads the two named lines. |
| TC-021 | FR-AGENTTEST-007, UC-AGENTTEST-002 | integration | Given a copy where a planted offender is first added and then removed. When the suite runs under both shells after each step. Then it fails with the offender and passes after removal. | Repeated runs leave no state behind (the module copy is the only thing changed). |
| TC-022 | FR-AGENTTEST-008, UC-AGENTTEST-001 | gate | Given the branch. When the diff against the base branch is listed. Then no path under `agent/module/` and not `agent/build.sh` appears. | Includes `.prop` and `META-INF`. |
| TC-023 | FR-AGENTTEST-009, UC-AGENTTEST-003 | gate | Given `agent/README.md`. When its tests section is read. Then it mentions that the suite runs with `sh` and with `busybox sh`, and that the fakes also work with a busybox that has standalone applets, and it gives both commands from the repository root. | Text checked with a search for `busybox sh` and `standalone` in the tests section. |
| TC-024 | FR-AGENTTEST-010, UC-AGENTTEST-001 | gate | Given `agent/tests/run.sh`. When `shellcheck -x -s sh agent/tests/run.sh` runs. Then it prints nothing and exits `0`. | The new code uses no bashisms; the suite also runs under dash and busybox (TC-001, TC-002). |

## Coverage

- FR-AGENTTEST-001: TC-001, TC-002, TC-003, TC-004
- FR-AGENTTEST-002: TC-003, TC-004, TC-005, TC-006, TC-007
- FR-AGENTTEST-003: TC-008
- FR-AGENTTEST-004: TC-009, TC-010, TC-011, TC-012
- FR-AGENTTEST-005: TC-013, TC-014, TC-015, TC-016
- FR-AGENTTEST-006: TC-017, TC-018, TC-019
- FR-AGENTTEST-007: TC-012, TC-020, TC-021
- FR-AGENTTEST-008: TC-022
- FR-AGENTTEST-009: TC-023
- FR-AGENTTEST-010: TC-024
- UC-AGENTTEST-001: TC-001 to TC-008, TC-022, TC-024. UC-AGENTTEST-002: TC-009 to TC-021. UC-AGENTTEST-003: TC-023.
