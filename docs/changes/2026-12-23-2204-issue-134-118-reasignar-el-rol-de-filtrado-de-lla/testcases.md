# Test cases: issue #134, agent reassigns the call-screening role

Level for all cases: integration of the agent scripts with fake Android commands in `PATH` (`agent/tests/run.sh`; no
device). The fake `cmd role` records every call in `$WORK/calls` and answers `get-role-holders` with the holder stored in
a file; it can be set to fail on the read or on the assignment. Cases run under `sh` and `busybox sh`. Expected values
are literals (call counts, log text, holder file contents).

Common Given: locator `com.jorge.locator` installed with its APK as a real file, all permissions granted, locator
running, unless stated.

| TC | Covers | Given / When / Then | Corner cases |
|---|---|---|---|
| TC-001 | FR-AGENTROLE-001, UC-AGENTROLE-001 | Given holder file empty. When one cycle runs. Then calls contain exactly one `cmd role add-role-holder` for `android.app.role.CALL_SCREENING` user `0` naming `com.jorge.locator`, holder file now `com.jorge.locator`, and the log contains one line `call screening role assigned`. | Assignment happens in the same cycle, not the next. |
| TC-002 | FR-AGENTROLE-002, UC-AGENTROLE-001 | Given holder is `com.jorge.locator`, APK already copied. When a cycle runs. Then 0 add-role-holder calls, at least one read of holders, log unchanged (byte size equal), no copy made. | Repeated: three cycles in a row stay silent. |
| TC-003 | FR-AGENTROLE-003, FR-AGENTROLE-001, UC-AGENTROLE-002 | Given holder empty and the state of a fresh boot (no per-boot state files). When the first cycle runs. Then the role is assigned and the log has `call screening role assigned`. | Locator also stopped at boot: it is started idle in the same cycle. |
| TC-004 | FR-AGENTROLE-004, FR-AGENTROLE-001, UC-AGENTROLE-002 | Given locator previously cycled with role, then its APK path changes (update) and the holder is empty. When one cycle runs. Then in that cycle 5 `pm grant` calls (or those missing), the APK is copied, and the role is assigned (1 add-role-holder). | Update with holder already the locator: no assignment (FR-AGENTROLE-002). |
| TC-005 | FR-AGENTROLE-005, FR-AGENTROLE-001, UC-AGENTROLE-001, UC-AGENTROLE-004 | Given a quiet cycle with the locator as holder. When the holder file is set to `org.example.dialer` and the next cycle runs. Then the holder file is `com.jorge.locator` and the log has one `call screening role assigned`. | Settings removal (holder empty) gives the same result. |
| TC-006 | FR-AGENTROLE-006, UC-AGENTROLE-001 | Given the fake `cmd role` fails on `get-role-holders` (non-zero exit, no output) and assignment works. When a cycle runs. Then one add-role-holder call is made and the log has `call screening role assigned`. | Empty output with exit 0 also counts as not holding. |
| TC-007 | FR-AGENTROLE-007, FR-AGENTROLE-001, UC-AGENTROLE-003 | Given the assignment fails and the APK path is A. When two cycles run. Then add-role-holder calls = 2, `call screening role failed` appears exactly once in the log, 5 permissions are granted, the APK is copied and the locator is started in those cycles. | Failure never aborts the cycle. |
| TC-008 | FR-AGENTROLE-007, UC-AGENTROLE-003 | Given TC-007 state, the APK path changes to B and the assignment still fails. When a cycle runs. Then the log has `call screening role failed` twice in total. | Same path afterwards: still two. |
| TC-009 | FR-AGENTROLE-007, FR-AGENTROLE-001, UC-AGENTROLE-003 | Given TC-007 state, the assignment now works. When the next cycle runs. Then the holder is the locator and the log has `call screening role assigned`. | Failed-marker does not suppress later success logging. |
| TC-010 | FR-AGENTROLE-008, UC-AGENTROLE-001 | Given the locator not installed and no stashed APK. When a cycle runs. Then no call to `cmd role` is recorded (0 lines matching `cmd role`). | Uninstalled with a stashed APK: it is reinstalled and the role is then checked (see TC-011). |
| TC-011 | FR-AGENTROLE-001, FR-AGENTROLE-008, UC-AGENTROLE-001 | Given the locator was seen, then uninstalled (stash exists) and the holder empty. When a cycle runs. Then the agent reinstalls from the stash and in that cycle assigns the role (1 add-role-holder). | Persistence flow of #94. |
| TC-012 | FR-AGENTROLE-009 | Given the runs of TC-001, TC-005, TC-007 (assigned and failed). When all recorded `cmd role` calls and the log are inspected. Then every `cmd role` call names only `android.app.role.CALL_SCREENING` and `com.jorge.locator` (and an overridden `LOCATOR_PACKAGE=org.example.locator` in a variant run); no other role or package appears; the role log lines equal exactly `call screening role assigned` / `call screening role failed` with no digits, ids or coordinates. | Custom package from `agent.conf` is the one assigned. |
| TC-013 | FR-AGENTROLE-009 | Given the module sources. When the existing scope test greps for network and capture commands. Then it still passes, and no `cmd role` use other than the call-screening role is present. | Regression of the scope test. |
| TC-014 | FR-AGENTROLE-002, FR-AGENTROLE-001 | Given all quiet except one permission revoked and the holder correct. When a cycle runs. Then the permission is granted, no add-role-holder call is made, and the log only has the permission line. | Role and permissions independent. |
| TC-015 | FR-AGENTROLE-010, UC-AGENTROLE-004 | Given `agent/README.md`. When its text is checked (grep in the test or review). Then «What it does today» and «Contract with the locator» each mention checking and assigning the call-screening role every cycle, the latter that a quiet cycle also reads the holder, and the manual checklist has the two steps: role removed then `call screening role assigned` within one cycle, and reboot without role then the locator holds it after the first cycle. | Wording of log strings matches the code literals. |
| TC-016 | FR-AGENTROLE-010, FR-AGENTROLE-003, FR-AGENTROLE-005, UC-AGENTROLE-004 | Manual on the reference device (Android 14, not run by the pipeline): follow the README checklist. Then the log shows `call screening role assigned` and the locator holds the role. | Needs human review; the failure path is searched with `call screening role failed`. |

## Coverage

FR-AGENTROLE-001: TC-001, 003, 004, 005, 009, 011, 014. FR-AGENTROLE-002: TC-002, 004, 014. FR-AGENTROLE-003: TC-003, 016.
FR-AGENTROLE-004: TC-004. FR-AGENTROLE-005: TC-005, 016. FR-AGENTROLE-006: TC-006. FR-AGENTROLE-007: TC-007, 008, 009.
FR-AGENTROLE-008: TC-010, 011. FR-AGENTROLE-009: TC-012, 013. FR-AGENTROLE-010: TC-015, 016.
UC-AGENTROLE-001: TC-001, 002, 005, 006, 010, 011. UC-AGENTROLE-002: TC-003, 004. UC-AGENTROLE-003: TC-007, 008, 009.
UC-AGENTROLE-004: TC-005, 015, 016.
