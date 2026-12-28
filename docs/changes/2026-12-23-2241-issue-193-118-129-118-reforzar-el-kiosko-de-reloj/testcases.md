# Test cases: agent kiosk hardening, component `agent` (#193, part of #129)

This is the `agent` part of `docs/changes/2026-12-23-0804-issue-129-118-reforzar-el-kiosko-de-reloj-desde-e/testcases.md`.
The component owns every case of that catalogue: TC-001 to TC-043 keep their IDs and definitions, and are mapped below to
the section of `agent/tests/run.sh` that holds them (technical specification, "Test design"). The agent has no other
component to run against, so TC-044 to TC-056 are the **contract** cases derived from the examples of
`docs/specifications/agent-kiosk-hardening/contract.md`, answered as its consumer: the agent reads a fake state file and
calls fake Android commands, with no locator code.

Common setup: level **integration** in `agent/tests/run.sh` (the real scripts under `agent/module/`, fake `cmd`, `pm`, `am`,
`dumpsys`, `pidof`, `getprop` in `PATH` recording every call in `$WORK/calls`, device state in files under `$WORK/dev/`).
The test clock is simulated: tests call `kiosk_tick` n times, with t = n × `KIOSK_TICK`. Package names are fake
(`com.example.*`) except the locator's `com.jorge.locator`, which is the fixed contract value. Fixture **F** is the one of
the parent catalogue (locator installed, icon apps `browser`, `chat`, `music`, `dialer`, `clock`, `emergency`, `locator`,
icon-less `gms`, `sysui`, nothing suspended, state `NORMAL`).

## Cases of the parent catalogue (agent component)

| TC | Covers | Level | Section in `agent/tests/run.sh` |
|---|---|---|---|
| TC-001 | FR-AGENTKIOSK-001, 003, 004, 005, 012; UC-001 | integration | `kiosk: apply` |
| TC-002 | FR-AGENTKIOSK-005; UC-001 | integration | `kiosk: apply` |
| TC-003 | FR-AGENTKIOSK-005; UC-001 | integration | `kiosk: apply` |
| TC-004 | FR-AGENTKIOSK-005, 010; UC-001, 002 | integration | `kiosk: apply` |
| TC-005 | FR-AGENTKIOSK-002, 008, 009, 010, 011, 012; UC-002 | integration | `kiosk: restore` |
| TC-006 | FR-AGENTKIOSK-008, 012; UC-002 | integration | `kiosk: restore` |
| TC-007 | FR-AGENTKIOSK-001; UC-001, 002 | integration | `kiosk: cadence and quiet cycles` |
| TC-008 | FR-AGENTKIOSK-001; UC-001, 002 | integration | `kiosk: cadence and quiet cycles` |
| TC-009 | FR-AGENTKIOSK-002; UC-002 | integration | `kiosk: restore` |
| TC-010 | FR-AGENTKIOSK-002; UC-001 | integration | `kiosk: restore` |
| TC-011 to TC-014 | FR-AGENTKIOSK-006, 007; UC-003 | integration | `kiosk: foreground` (TC-013 table-driven) |
| TC-015 | FR-AGENTKIOSK-006, 022; UC-003 | integration | `kiosk: cadence and quiet cycles` |
| TC-016 | FR-AGENTKIOSK-011; UC-003 | integration | `kiosk: cadence and quiet cycles` |
| TC-017, TC-018 | FR-AGENTKIOSK-006, 007, 017; UC-003 | integration | `kiosk: foreground` |
| TC-019 to TC-025 | FR-AGENTKIOSK-005, 006, 010, 020, 021; UC-002, 004 | integration | `kiosk: playback and new apps` |
| TC-026 to TC-030 | FR-AGENTKIOSK-008 to 015; UC-005 | integration | `kiosk: boot` (fresh shell, same `$ATALAYA_DIR`) |
| TC-031 to TC-033 | FR-AGENTKIOSK-016; UC-006 | integration | `kiosk: failures and log` (TC-033 in `cadence`) |
| TC-034 | FR-AGENTKIOSK-012, 016; UC-002, 006 | integration | `kiosk: restore` |
| TC-035 | FR-AGENTKIOSK-017; UC-006 | integration | `kiosk: failures and log` |
| TC-036 | FR-AGENTKIOSK-017; UC-006 | integration | `kiosk: cadence and quiet cycles` |
| TC-037 to TC-039 | FR-AGENTKIOSK-018, 022; UC-007 | integration | `kiosk: scope and regression` |
| TC-040 | FR-AGENTKIOSK-001, 022; UC-001 | integration | `kiosk: cadence and quiet cycles` (pid file under `$KIOSK_RUN_DIR`) |
| TC-041 | FR-AGENTKIOSK-019; UC-007 | static (`grep -c` over `agent/README.md`) | `kiosk: documentation` |
| TC-042 | FR-AGENTKIOSK-005, 016; UC-001, 006 | integration | `kiosk: apply` |
| TC-043 | FR-AGENTKIOSK-001 to 022; UC-007 | manual on the XCover, Android 14 (checklist in `agent/README.md`) | not automated |

Given / When / Then and corner cases of TC-001 to TC-043 are those of the parent catalogue, unchanged.

## Contract cases (agent as consumer of `contract.md`)

Section `# ---- kiosk: contract ----` in `agent/tests/run.sh`. `KIOSK_STATE_FILE` points at `$WORK/dev/locator-state`.

| TC | Covers | Level | Given / When / Then | Corner cases |
|---|---|---|---|---|
| TC-044 | FR-AGENTKIOSK-001; UC-001; contract 1 | integration, contract | Given F and the file content exactly `LOCKED\n`. When `kiosk_tick` runs (≤ 10 ticks). Then hardening is applied (kiosk home set, bar disabled, `{browser, chat, music}` suspended). | Example `LOCKED\n` of the contract. |
| TC-045 | FR-AGENTKIOSK-002, 011; UC-002; contract 1 | integration, contract | Given hardening applied and the file rewritten to exactly `NORMAL\n`. When `kiosk_tick` runs (≤ 10 ticks). Then hardening is removed and the device equals the pre-hardening snapshot. | Example `NORMAL\n` of the contract. |
| TC-046 | FR-AGENTKIOSK-001, 015; UC-001, 005; contract 1 | integration, contract | Given F, state `NORMAL` and, one case each, the file absent, empty, `locked\n`, `LOCKED` with trailing spaces, `LOCKED\nNORMAL\n`, `UNKNOWN\n`, `1\n`. When `kiosk_tick` runs 130 times. Then no hardening call is in `$WORK/calls`, nothing is suspended and the log has no line. | Unreadable is never read as `LOCKED`; absent, empty, wrong case, extra text, two lines. |
| TC-047 | FR-AGENTKIOSK-014, 015; UC-005; contract 1, 4 | integration, contract | Given hardening applied and then the file becomes unreadable (absent, then empty, then `garbage\n`). When fewer than 120 ticks have run since the loop start. Then hardening stays and no restoration call is made. When the 120th tick has run. Then hardening is removed (device equals the snapshot) and the log has one `kiosk hardening removed` line. | Older locator without section 1: grace boundary 119 / 120 ticks. |
| TC-048 | FR-AGENTKIOSK-001, 002; UC-002; contract 1 | integration, contract | Given hardening applied and the locator package then uninstalled while the file still says `LOCKED\n`. When `kiosk_tick` runs (≤ 5 ticks). Then hardening is removed. Given the locator not installed, the file `LOCKED\n` and nothing applied. Then no hardening call is made. | Stale file never wins over "not installed". |
| TC-049 | FR-AGENTKIOSK-001, 018; UC-001, 007; contract 1 | integration, contract | Given the state file with a known checksum and modification time, hardening applied, then restored. Then the file is byte-identical and still present, and no call writes, `rm`s or `mv`s a path under the locator's `files/` directory (the agent only reads it with `cat`). | Reader never writes or deletes. |
| TC-050 | FR-AGENTKIOSK-001; UC-002; contract 1 | integration, contract | Given hardening applied, state `LOCKED\n`. When the file flips `NORMAL\n`, `LOCKED\n`, `NORMAL\n` on consecutive ticks. Then the final fake-device state equals the pre-hardening snapshot, each transition is applied in order, and every suspended package is either suspended (LOCKED) or restored, never left half done. | Flapping state; `suspended` and `applied` files consistent after each tick. |
| TC-051 | FR-AGENTKIOSK-006; UC-003; contract 3 | integration, contract | Given hardening applied and the foreground `com.example.browser/.Main`. When `kiosk_tick` runs. Then `$WORK/calls` has exactly one `am start -n com.jorge.locator/com.jorge.locator.kiosk.ClockLockActivity` and no other component is started. | Exact component string of the contract. |
| TC-052 | FR-AGENTKIOSK-006; UC-003; contract 3 | integration, contract | Given hardening applied and, one case each, the foreground `com.jorge.locator/com.jorge.locator.kiosk.ClockLockActivity` and `com.jorge.locator/com.jorge.locator.kiosk.KioskHome`. When `kiosk_tick` runs. Then no kiosk-return call is made and the log is unchanged. Given the foreground `com.jorge.locator/com.jorge.locator.MainActivity`. Then the kiosk is returned. | Alias counts as the kiosk; another locator class does not. |
| TC-053 | FR-AGENTKIOSK-003, 008; UC-001, 002; contract 3 | integration, contract | Given F. When `LOCKED` is applied. Then the calls contain `cmd role add-role-holder --user 0 android.app.role.HOME com.jorge.locator` exactly once and the home holder in the fake device is `com.jorge.locator`; on `NORMAL` the holder is `com.example.launcher` again. | Home role holder is the locator package. |
| TC-054 | FR-AGENTKIOSK-003, 006, 008; UC-001, 003; contract 3 | integration, contract | Given `LOCATOR_PACKAGE` set to `com.example.otherloc` in `agent.conf` and installed. When hardening is applied and a non-allowed foreground is seen. Then the home holder is `com.example.otherloc`, the return call is `am start -n com.example.otherloc/com.jorge.locator.kiosk.ClockLockActivity` and the foreground `com.example.otherloc/com.jorge.locator.kiosk.KioskHome` is allowed. | The package follows `LOCATOR_PACKAGE`; class names are fixed. |
| TC-055 | FR-AGENTKIOSK-003, 016; UC-001, 006; contract 4 | integration, contract | Given a locator without the alias: the fake `cmd role add-role-holder` for the locator fails. When `LOCKED` is applied. Then the bar is disabled and `{browser, chat, music}` are suspended, the log has exactly one `kiosk: step home failed` line (no package name), and each following tick calls `add-role-holder` once more and adds no log line. When the fake starts to succeed. Then the home step completes at the next tick with no new log line. | Older locator without section 2; retry each second while `LOCKED`; stops on `NORMAL`. |
| TC-056 | FR-AGENTKIOSK-014, 015; UC-005; contract 1, 4 | integration, contract | Given a device that rebooted with a stale `LOCKED\n` file from before the reboot, hardening recorded as not applied, and the locator state still stale `NORMAL\n` at first. When the agent starts. Then no hardening call is made until the file reads `LOCKED\n`; once it does, hardening is applied within 10 ticks. Given hardening recorded as applied and the file stale `LOCKED\n` at start. Then the re-application happens once and a later `NORMAL\n` restores it. | The agent reads whatever the file says; replacement of the stale value is the locator's duty (contract 1). |

## Coverage by requirement

| FR | Cases |
|---|---|
| FR-AGENTKIOSK-001 | TC-007, TC-008, TC-040, TC-044, TC-046, TC-048, TC-049, TC-050 (TC-001, TC-005) |
| FR-AGENTKIOSK-002 | TC-005, TC-009, TC-010, TC-045, TC-048 |
| FR-AGENTKIOSK-003 | TC-001, TC-053, TC-054, TC-055 |
| FR-AGENTKIOSK-004 | TC-001, TC-044 |
| FR-AGENTKIOSK-005 | TC-001, TC-002, TC-003, TC-004, TC-025, TC-042 |
| FR-AGENTKIOSK-006 | TC-011, TC-012, TC-013, TC-014, TC-015, TC-017, TC-022, TC-051, TC-052, TC-054 |
| FR-AGENTKIOSK-007 | TC-013, TC-014, TC-018 |
| FR-AGENTKIOSK-008 | TC-005, TC-006, TC-028, TC-053, TC-054 |
| FR-AGENTKIOSK-009 | TC-005, TC-028 |
| FR-AGENTKIOSK-010 | TC-004, TC-005, TC-021, TC-023, TC-028 |
| FR-AGENTKIOSK-011 | TC-005, TC-016, TC-045 |
| FR-AGENTKIOSK-012 | TC-005, TC-006, TC-028, TC-034 |
| FR-AGENTKIOSK-013 | TC-026 |
| FR-AGENTKIOSK-014 | TC-027, TC-028, TC-029, TC-047, TC-056 |
| FR-AGENTKIOSK-015 | TC-030, TC-046, TC-047, TC-056 |
| FR-AGENTKIOSK-016 | TC-031, TC-032, TC-033, TC-034, TC-042, TC-055 |
| FR-AGENTKIOSK-017 | TC-017, TC-035, TC-036 |
| FR-AGENTKIOSK-018 | TC-037, TC-038, TC-049 |
| FR-AGENTKIOSK-019 | TC-041, TC-043 |
| FR-AGENTKIOSK-020 | TC-019, TC-020, TC-021, TC-022, TC-023 |
| FR-AGENTKIOSK-021 | TC-024, TC-025 |
| FR-AGENTKIOSK-022 | TC-015, TC-039, TC-040 |

## Use-case coverage

UC-AGENTKIOSK-001: TC-001–004, 007, 008, 044, 049, 053–055. UC-002: TC-005, 006, 009, 034, 045, 048, 050, 053.
UC-003: TC-011–018, 051, 052, 054. UC-004: TC-019–025. UC-005: TC-026–030, 046, 047, 056.
UC-006: TC-031–036, 055. UC-007: TC-037–039, 041, 043, 049.
