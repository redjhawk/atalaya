# Test cases — #244 (part of #151), component `agent`

Level **A** = `agent/tests/run.sh` (fake `pm`, `dumpsys`, `am`, ... in PATH, calls recorded in `$WORK/calls`, run under
dash and busybox sh). IDs are those of `docs/changes/2026-12-26-2339-issue-151-122-avisar-por-sms-con-ubicacion-y-llam/testcases.md`
(TC-071 is split into TC-071a..e; TC-075 and TC-076 are contract cases). `FR-nnn` is `FR-ANTIALERT-nnn` or `FR-AGENTPERM-nnn` as
written. Permissions are `android.permission.*`; "eight" = the five existing plus `SEND_SMS`, `CALL_PHONE`, `ANSWER_PHONE_CALLS`.
`$ALL` of the test file becomes the eight names; `$FIVE` is the previous list (locator before #151); `$FOUR` stays as is.

| TC | FR / UC | Lvl | Given / When / Then | Corners |
| --- | --- | --- | --- | --- |
| TC-071a | FR-ANTIALERT-054, FR-AGENTPERM-001 · UC-ANTIALERT-017, UC-AGENTPERM-001 | A | Given a locator that declares all eight permissions, none granted, when the first cycle runs, then `pm grant com.jorge.locator` is called 8 times, and exactly once each for `android.permission.SEND_SMS`, `CALL_PHONE` and `ANSWER_PHONE_CALLS` (and once each for the five existing ones). | first cycle; each new permission by name |
| TC-071b | FR-ANTIALERT-054, FR-AGENTPERM-001 · UC-ANTIALERT-017 | A | Given an APK path different from the one applied last, when a cycle runs, then 8 grants. Same APK, locator running, all eight granted: `pm grant` 0 times, nothing written to the log. | update; quiet cycle stays quiet |
| TC-071c | FR-ANTIALERT-054, FR-AGENTPERM-002 · UC-ANTIALERT-017 | A | Given all eight declared and only `SEND_SMS` revoked (the others granted), same APK, when a cycle runs, then it is granted again on that cycle (`pm grant ... SEND_SMS` once). Same for `CALL_PHONE` and `ANSWER_PHONE_CALLS` revoked alone. | one revoked among eight; each of the three |
| TC-071d | FR-AGENTPERM-003 · UC-ANTIALERT-017 | A | Given a locator before #151 declaring only the five, all granted, when a cycle runs, then 5 grants on the first cycle (none of the three new names), no `grant failed` line in the log; with the same APK and running, a later cycle has 0 grants and writes nothing to the log (undeclared ones are not "missing"). Declaring five plus only `SEND_SMS`: 6 grants. | undeclared not granted nor counted missing |
| TC-071e | FR-AGENTPERM-004 · UC-ANTIALERT-017 | A | Given an unreadable permission state (empty `dumpsys` output), when a cycle runs, then 8 grants (the eight, not five). | unreadable state |
| TC-071f | FR-AGENTPERM-005, FR-ANTIALERT-054, FR-ANTIALERT-069 · UC-ANTIALERT-017 | A | `agent/README.md` lists the eight permission names (a grep for each of `SEND_SMS`, `CALL_PHONE`, `ANSWER_PHONE_CALLS`, plus the five) and says "eight"; it still states the rule that only declared permissions count. | doc check |
| TC-071g | FR-ANTIALERT-054 · UC-ANTIALERT-017 | A | The module's existing "never captures" and "never talks to the network" checks still pass with the new permissions (no `sms`, `am start ... CALL`, `service call isms`, `content://sms`, `telecom` commands, `curl`...). The agent grants only: it never sends an SMS or places a call. | no capture, no network; grant only |
| TC-075 | FR-ANTIALERT-054 · UC-ANTIALERT-017 | A | **contract** Given the contract's examples (route `GET /anti-theft-alerts/{device}`, `POST /anti-theft-alerts/{device}/results`, command `RELOAD_ANTI_THEFT`), when the module's scripts are scanned, then none mentions those routes, the command type or the contract's JSON keys (`pending`, `activation_id`, `not_sent_offline`): the agent is not a party of the device-API contract. | agent outside the contract |
| TC-076 | FR-ANTIALERT-054 · UC-ANTIALERT-017 | A | **contract** Given a `dumpsys package` fake that lists the three permissions as requested (as the locator's manifest of TC-070 declares them) with `granted=false`, when the cycle runs, then the grant calls are exactly `pm grant com.jorge.locator android.permission.<NAME>` for each of the eight, with no extra argument or flag (this is the grant command that `apps/locator/README.md` documents, FR-ANTIALERT-069). | grant command shape |

## Existing agent tests to update

The tests that assume five permissions (`first cycle grants the five permissions`, `an updated locator gets its permissions
again`, `a revoked permission is granted again`, `unreadable permission state ...`, and `fake_permissions "$ALL" "$ALL"` in
`setup`) change their expected count from 5 to 8 and their `$ALL` list to eight names, so TC-071a, b, c and e replace them. The
tests with `$FOUR` (locator before #83) keep their meaning: with four declared, 4 grants; undeclared ones are not granted.

## Coverage

- FR-ANTIALERT-054: TC-071a, b, c, g, f, TC-075, TC-076
- FR-AGENTPERM-001: TC-071a, b
- FR-AGENTPERM-002: TC-071c
- FR-AGENTPERM-003: TC-071d
- FR-AGENTPERM-004: TC-071e
- FR-AGENTPERM-005: TC-071f
- FR-ANTIALERT-069 (agent part): TC-071f
- UC-ANTIALERT-017: TC-071a–g, TC-075, TC-076
- UC-AGENTPERM-001: TC-071a
