# Test cases: agent kiosk hardening, locator part (#192, part of #129)

Scope: the component `locator`. It is the producer of `docs/specifications/agent-kiosk-hardening/contract.md` sections 1
and 2 (kiosk state file, home alias); sections 3 and 4 are used by the agent and only constrain the locator through the
names of the activity and alias. The agent's own cases (TC-001–TC-043 of
`docs/changes/2026-12-23-0804-issue-129-118-reforzar-el-kiosko-de-reloj-desde-e/testcases.md`) are proven in
`agent/tests/run.sh` and are not repeated here. The locator's part of `FR-AGENTKIOSK-001`, `-003` and `-013`
(cross-component, TS-AGENTKIOSK-008) is: publish the decided state, and be eligible as home. The locator's own kiosk
decision (`FR-KIOSK-008`) is unchanged and its existing tests must keep passing.

Numbering: `TC-5NN`, to not collide with the locator's earlier cases. All cases are JVM unit/integration tests under
`apps/locator/app/src/test/` through the public behaviour of the real `KioskController` and its real stores on a
temporary directory (the app's `filesDir`), with the existing fakes (`FakeClock`, `FakeKioskSurface`, `FakeChangeAlarm`,
`KioskRig`). "State file" is `<dir>/kiosk-state`, read as bytes. All values are fake; no real location or id is used.
Cases marked **contract** are derived from the examples of `contract.md`.

## Cases

| TC | Covers | Level | Given / When / Then | Corner cases |
|---|---|---|---|---|
| TC-501 | FR-AGENTKIOSK-001, 013; contract 1; UC-AGENTKIOSK-001 | integration | **contract.** Given a rig with schedule daily 22:00–07:00, clock 22:30, empty dir. When `reevaluate()` runs. Then `<dir>/kiosk-state` exists and its bytes are exactly `LOCKED\n` (7 bytes, UTF-8, no BOM, no spaces). | Exact byte content, trailing newline. |
| TC-502 | FR-AGENTKIOSK-001; contract 1; UC-AGENTKIOSK-002 | integration | **contract.** Given the same rig, clock 12:00. When `reevaluate()` runs. Then the file bytes are exactly `NORMAL\n`. | No schedules stored at all also gives `NORMAL\n`. |
| TC-503 | FR-AGENTKIOSK-001; contract 1; UC-AGENTKIOSK-001, 002 | integration | Given the rig at 21:00 (file `NORMAL\n`). When the clock reaches 22:00 and `reevaluate()` runs, then at 07:00 next day. Then the file is `LOCKED\n` after the first and `NORMAL\n` after the second. | Both boundaries of the schedule (start inclusive, end exclusive as in FR-KIOSK). |
| TC-504 | FR-AGENTKIOSK-001; contract 1 | integration | Given a rig where the surface's `beforeShow` hook reads the state file. When `reevaluate()` locks. Then the hook saw `LOCKED\n` (the file is written before the kiosk is shown). Same for `hide`: a probe taken at hide time sees `NORMAL\n`, i.e. the file changes before the surface does. | Write-before-apply order for both directions. |
| TC-505 | FR-AGENTKIOSK-001; contract 1 | integration | Given `allowShow = false` (Android refuses to show the kiosk) and a locked schedule. When `reevaluate()` runs. Then it returns false and the file is `LOCKED\n` (the decision, not what is on screen). | Refused show keeps `LOCKED`. |
| TC-506 | FR-AGENTKIOSK-001; contract 1 | integration | Given a `LOCK` order (`lock()`) outside any schedule, then `unlock()` inside a schedule. Then the file is `LOCKED\n` after the first and `NORMAL\n` after the second; an order dropped by a schedule change (FR-KIOSK order rules) writes the new decision. | The file follows the same decision as the order logic, not the schedule alone. |
| TC-507 | FR-AGENTKIOSK-001; contract 1; UC-AGENTKIOSK-005 | integration | Given a stale file `LOCKED\n` left by an earlier process and a new rig (`recreate()`) whose decision is `NORMAL`. When the first `reevaluate()` of the process runs. Then the file is `NORMAL\n` (always written on the first evaluation, although content was never written by this process). Mirror: stale `NORMAL\n` with decision `LOCKED` becomes `LOCKED\n`. | Stale value from before a reboot is replaced. |
| TC-508 | FR-AGENTKIOSK-001; contract 1 | integration | Given a stale file with garbage content (`xyz`, empty, `LOCKED` without newline) and a new process. When the first `reevaluate()` runs. Then the file is exactly the decided value plus `\n`. | Corrupt/empty prior content. |
| TC-509 | FR-AGENTKIOSK-001; contract 1 | integration | Given a rig that evaluated `LOCKED` and the file's last-modified time and inode are noted (or the file is replaced by a sentinel written from outside the process). When `reevaluate()` is called 5 more times with the same decision. Then the file is not rewritten: the sentinel is still there / the modification time is unchanged. When the decision changes, it is rewritten. | Written only when the content differs from the last one written by this process. |
| TC-510 | FR-AGENTKIOSK-001; contract 1 | integration | Given any sequence of evaluations (lock, unlock, repeated, `replaceSchedules`, `replaceIfDifferent` with the same set). Then after each, the directory holds no file other than `kiosk-state` and the app's existing stores (no leftover temporary file), and the file content is always one of the two valid values. | Atomic write (temp + rename leaves nothing behind). |
| TC-511 | FR-AGENTKIOSK-001; contract 1 | integration | Given a state file whose directory is read-only or write fails (`IOException`). When `reevaluate()` runs. Then it does not throw, the kiosk is still shown/hidden as decided, the alarm is armed, and the return value is the show result. | Failing to publish never blocks the kiosk (FR-KIOSK). |
| TC-512 | FR-AGENTKIOSK-001; contract 1; UC-AGENTKIOSK-005 | integration | Given a `LOCKED` rig that is restarted at 23:00 (`recreate()`, then `reevaluate()`), then restarted again after the schedule ended at 08:00. Then the file is `LOCKED\n` and then `NORMAL\n`. | Restart (process death, boot) in and out of the window. |
| TC-513 | FR-AGENTKIOSK-001; contract 1 | integration | Given the rig with a zone change (Madrid→Athens) that moves the decision across the boundary, and a time change. When `reevaluate()` runs. Then the file holds the decision for the new zone. | Time/zone change re-evaluations publish too. |
| TC-514 | FR-AGENTKIOSK-013; contract 1 | integration | Given any decision. Then the file content has no ids, times, coordinates, schedules or package names: it is one of exactly two literal strings, and no other file name in the dir is created by this feature. | "The file holds no ids, times, locations or schedules". |
| TC-515 | FR-AGENTKIOSK-001; contract 1 | integration | Given two threads calling `reevaluate()` and `lock()` concurrently 200 times with a reader thread reading the file in a loop. Then every read returns exactly `LOCKED\n` or `NORMAL\n` (never empty, partial or absent after the first write). | Concurrency, atomicity as seen by the agent. |
| TC-516 | FR-AGENTKIOSK-003; contract 2; UC-AGENTKIOSK-001 | unit (manifest) | **contract.** Given the app manifest (merged debug manifest, the file the existing `ManifestTest` reads). When parsed. Then `<application>` contains exactly one `<activity-alias>` named `.kiosk.KioskHome` with `targetActivity=".kiosk.ClockLockActivity"`, `exported="true"`, `enabled="true"`, and one intent filter with action `android.intent.action.MAIN` and exactly the categories `android.intent.category.HOME` and `android.intent.category.DEFAULT`. | Resolved class `com.jorge.locator.kiosk.KioskHome` in the merged manifest. The alias has no `android:permission`. |
| TC-517 | FR-AGENTKIOSK-003; contract 2 | unit (manifest) | **contract.** Given the same manifest. Then the `ClockLockActivity` element is unchanged: `exported="false"`, `launchMode="singleInstance"`, `excludeFromRecents="true"`, and it has no HOME category in its own filters. | Only the alias, never the activity, is a home candidate; the activity stays non-exported so `am start -n` as root is the only way in (contract 3). |
| TC-518 | FR-AGENTKIOSK-003; contract 2 | unit (manifest) | Given the manifest. Then no other component declares the HOME category, the alias has exactly one intent filter, and the set of declared permissions is still exactly `ALLOWED_PERMISSIONS` (the alias adds no permission; existing TC-089 keeps passing). | No other launcher-like entry; no new permission. |
| TC-519 | FR-AGENTKIOSK-003; contract 2 | unit (manifest) | Given a manifest checker fixture with an alias whose `exported` is false, or whose `enabled` is false, or whose category is missing, or whose target is another activity. When checked. Then each is reported as a violation (the checker rejects them) and the real manifest passes. | Negative cases of the checker, as `ManifestTest` does for permissions. |
| TC-520 | FR-AGENTKIOSK-003; contract 2, 3 | unit | Given the compiled app. When the class `com.jorge.locator.kiosk.ClockLockActivity` is loaded by name. Then it exists; the alias name `com.jorge.locator.kiosk.KioskHome` is declared only in the manifest (no Kotlin class needed). | The component names the agent uses (contract 3) exist. |
| TC-521 | FR-AGENTKIOSK-001, 003; UC-AGENTKIOSK-001 | integration | Given a rig with a locked schedule where the surface is the existing fake (`show()` starts `ClockLockActivity`). When Home is pressed (`leave()`) and `reevaluate()` runs. Then the kiosk comes back (`shows == 2`) exactly as before this change; the state file stays `LOCKED\n`. | Existing back/home interception is unchanged (regression). |
| TC-522 | FR-AGENTKIOSK-018; UC-AGENTKIOSK-007 | integration | Given the full existing kiosk, order, restart, sync and command suites. When run with the new code. Then they all pass with unchanged expectations, and the manifest tests (permissions, service types, no forbidden permission) pass. | Regression: no network, no new permission, no behaviour change when the agent is absent. |
| TC-523 | FR-AGENTKIOSK-001; contract 1 | integration (real HTTP) | Given a `KioskChannelRig` against `MockWebServer`: a server `lock` command arrives over the command channel. When the kiosk handles it. Then the state file becomes `LOCKED\n`, and after an `unlock` command, `NORMAL\n`; and after the schedule fetch replaces the set so that it covers now, `LOCKED\n`. | The flow users actually trigger (server order and schedule sync) reaches the file; this is the flow-level case. |
| TC-524 | FR-AGENTKIOSK-001, 013; contract 1, 4 | integration | Given the app's start-up (`LocatorApplication` builds the controller with the real store over `filesDir`) — tested through the factory/builder the application uses with a temp dir. When the controller is built without a schedule ever fetched and `reevaluate()` runs at start. Then `NORMAL\n` is published (the file exists on a fresh install, so the agent does not see "unreadable" forever). | First evaluation of a process on a fresh install. |
| TC-525 | FR-AGENTKIOSK-003, 019; UC-AGENTKIOSK-007 | static | Given `apps/locator/README.md`. Then it documents the state file (path, the two values, written before show/hide, atomic) and the `KioskHome` alias (that it makes the locator eligible as home and is never the holder unless the agent hardens). | Docs for the contract the agent relies on. |

## Coverage by requirement

| FR | Cases |
|---|---|
| FR-AGENTKIOSK-001 (locator part: publish the decision) | TC-501–TC-513, TC-515, TC-521, TC-523, TC-524 |
| FR-AGENTKIOSK-003 (locator part: eligible as home) | TC-516–TC-521, TC-525 |
| FR-AGENTKIOSK-013 (locator part: stale state replaced, nothing private stored) | TC-501, TC-507, TC-514, TC-524 |
| FR-AGENTKIOSK-018 (locator unchanged otherwise) | TC-518, TC-522 |
| FR-AGENTKIOSK-019 (docs) | TC-525 |
| Other FR-AGENTKIOSK (002, 004–012, 014–017, 020–022) | agent only: proven by TC-001–TC-043 in `agent/tests/run.sh`; the locator has no part in them. |

## Use-case coverage

UC-AGENTKIOSK-001: TC-501, 503, 516, 521. UC-AGENTKIOSK-002: TC-502, 503. UC-AGENTKIOSK-005: TC-507, 512.
UC-AGENTKIOSK-007: TC-522, 525. The other use cases are agent behaviour.

## Contract coverage

| Contract item | Cases |
|---|---|
| 1 path, type, content `LOCKED\n` / `NORMAL\n` | TC-501, TC-502, TC-514 |
| 1 written before show/hide, same decision as applied | TC-504, TC-506 |
| 1 rewritten only on change, always on first evaluation of a process | TC-507, TC-508, TC-509 |
| 1 atomic | TC-510, TC-515 |
| 1 decision, not what is on screen | TC-505 |
| 1 holds no ids/times/locations | TC-514 |
| 2 alias attributes and filter | TC-516, TC-518, TC-519 |
| 2 `ClockLockActivity` unchanged, alias adds no permission | TC-517, TC-518 |
| 3 components the agent uses exist | TC-516, TC-520 |
| 4 compatibility (file absent for older builds is agent-side) | agent TC-009/010 in `agent/tests/run.sh`; locator side: TC-524 |
