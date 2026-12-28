# Test cases: high-frequency tracking in anti-theft mode, `agent` part (#240, part of #146)

Scope. The technical specifications of the change say "Agent: not affected" (`anti-theft-mode/technical.md`,
`locator-anti-theft-tracking/technical.md`, `tracking-status/technical.md`). The module does not talk to the server, so
it neither provides nor consumes any of the contract's examples (`GET /anti-theft-status/{device}`,
`ANTI_THEFT_CHANGED`, its ack, the `anti_theft` tracking state): those belong to the `server` and `locator` cases
TC-001 to TC-073 of `../2026-12-26-2323-issue-146-122-rastrear-con-alta-frecuencia-mientr/testcases.md`.
This part therefore holds regression cases that prove the module stays unaffected, and contract cases that prove the
module stays outside the contract. They are written in `agent/tests/run.sh` with its fakes in PATH (no device); the
numbers continue those of the whole change so they do not clash with it. All values are fake examples.

No new Android command is run by the module, so no new fake is needed.

| TC | Covers | Level | Given / When / Then | Corner cases |
|---|---|---|---|---|
| TC-074 | FR-ATTRACK-014, FR-ATTRACK-016; UC-ATTRACK-009 | Integration (fake `am`, `pm`, `pidof`) | Given the locator installed and stopped. When the watchdog runs one cycle. Then the recorded `am` calls are exactly one: `am start-foreground-service -n com.jorge.locator/.LocationService -a com.jorge.locator.action.BOOT`, with no extra (`--es`, `--ez`, `anti_theft`, `high_frequency`), so the shell root order cannot switch the locator into or out of high-frequency tracking. | Locator stopped at boot; same APK and running: still no `am` call; a repeated cycle adds none. |
| TC-075 | FR-ATTRACK-018; UC-ATTRACK-010 | Integration (fake `pm`, `dumpsys`) | Given a locator that declares all permissions. When the first cycle runs. Then exactly five `pm grant` calls are recorded, for ACCESS_FINE_LOCATION, ACCESS_COARSE_LOCATION, ACCESS_BACKGROUND_LOCATION, POST_NOTIFICATIONS and ACTIVITY_RECOGNITION (literal list in the test), none for another permission. | A sixth permission is never granted; a revoked one is granted again next cycle (existing behaviour kept). |
| TC-076 | FR-ATTRACK-014; UC-ATTRACK-009 | Unit (module scan) | Given the module scripts and `.prop`. When a test greps them for `anti-theft`, `anti_theft`, `ANTI_THEFT_CHANGED` and `high_frequency`. Then there are no matches: the agent has no knowledge of the mode. | Case-insensitive; nested `lib/` scripts included. |
| TC-077 | contract §1–§4; FR-ATTRACK-014; UC-ATTRACK-005 | Contract (module scan) | Given the module. When the existing network scan (`curl`, `wget`, `nc`, `ncat`, `socat`, `telnet`, URL schemes) and capture scan run over it. Then both pass, and the module has no `/anti-theft-status`, `/commands` or `/telemetry` path: the module is neither provider nor consumer of the contract's examples. | A planted `curl https://x` still fails the scan (existing TC-009/TC-010 stay green). |
| TC-078 | FR-ATTRACK-015; UC-ATTRACK-009 | Unit (document check) | Given `agent/README.md`. When a test reads it. Then it still lists the same five permissions and the BOOT action start, and states that the module never captures or talks to the network. | Documentation matches the code. |
| TC-079 | Whole change; UC-ATTRACK-010 | Suite | Given the agent suite and the checks. When `shellcheck -x -s sh` on the module and the tests, `sh agent/tests/run.sh` and `busybox sh agent/tests/run.sh` run. Then all pass with the previous cases unchanged. | dash and busybox sh. |

## Traceability

| Requirement | Cases |
|---|---|
| FR-ATTRACK-014 | TC-074, TC-076, TC-077 |
| FR-ATTRACK-015 | TC-078 |
| FR-ATTRACK-016 | TC-074 |
| FR-ATTRACK-018 | TC-075 |

No other requirement of the change is implemented in the `agent` component. Use cases: UC-ATTRACK-005 (TC-077),
UC-ATTRACK-009 (TC-074, TC-076, TC-077, TC-078), UC-ATTRACK-010 (TC-075, TC-079).
