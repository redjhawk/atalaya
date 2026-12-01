# Test cases: issue #30, locator foreground service with notification, boot start and shell command

Specifications: `docs/specifications/locator-foreground-service/functional.md` (FR-FGSERVICE-001…021) and
`docs/specifications/locator-one-shot/functional.md` (FR-ONESHOT-012 and FR-ONESHOT-019, corrected by this issue).
Use cases: UC-FGSERVICE-001…007, UC-ONESHOT-001…005. Decision: ADR 0005.

The #25 and #26 catalogues hold the locator's TC-001…TC-060. This change redefines the manual cases TC-052, TC-053,
TC-054, TC-056 and TC-059 (the notification no longer disappears when the one-shot ends) and adds TC-061 onwards.
TC-049 and TC-050 (unwritable cache) stay as they are and keep proving the report side of FR-ONESHOT-012. The other
cases are unchanged.

## Levels and boundaries

- **Unit (JVM)**: `apps/locator/app/src/test/`, run by `testDebugUnitTest`, without device, emulator or Robolectric.
  The location service is driven through its start events, as Android delivers them:
  - **shell command**: the start that `am start-foreground-service -n com.jorge.locator/.LocationService` produces
    (explicit component, no action, no extras);
  - **boot start**: what the boot-completed notice triggers;
  - **restart**: Android's restart of the service after it killed the process (a new process, no intent);
  - **dismissal**: Android's notice that the person dismissed the notification;
  - **other start**: an explicit start that carries an action or extras.
- **Boundaries faked in JVM tests** (and only these):
  - the **notification surface**: records every notification shown or updated (notification id, text, channel and its
    importance, number of actions, whether it has expanded content, whether it shows a time), every removal, the
    foreground start with its service type, and whether the service is running or stopped. "Visible notifications"
    means the ids shown and not removed;
  - the **permission state** (`FakePermissionState`): location (fine/coarse) and notifications granted or not;
  - the **location sources** (`FakeLocationSource`), which also count the requests they receive;
  - the **clock and virtual time**, as in #26 ("at T0+X" means virtual time advanced to T0+X; nothing sleeps);
  - battery and network state.
- **Integration (JVM, real file system)**: `last.json` lives in a real temporary directory (JUnit `TemporaryFolder`)
  and is read back as bytes and as JSON. The manifest check reads the real merged manifest of the debug build.
- **End-to-end (manual, on the device)**: `am`, `dumpsys`, the notification shade, boot, process kill and Android
  settings cannot be driven from the JVM. These cases are the manual checklist of `apps/locator/README.md`; the
  verify stage has no surface for them (see `no-feature-path.md`).
- **Documentation check**: README content, checked by reading `apps/locator/README.md` at review.

## Example values (all fake)

- `T0` = 1000000000000 ms, `HI` (high-accuracy reading delivered at T0+5000) and `NO_FIX_JSON` = `{"error":"no_fix"}`:
  as in the #26 catalogue.
- `PREV`: the content `last.json` holds before a case starts, unless it says otherwise:
  `{"lat":-1.5,"lon":-2.5,"acc":20.0,"ts":999999910000,"prov":"fused"}`. "Unchanged" means byte-identical to `PREV`.
- `IDLE` = «Atalaya activo»; `BUSY` = «Obteniendo la ubicación».
- "With permissions": location (fine and coarse) and notifications granted.
- "No position": high-accuracy never answers, no last known position, network never.

## Existing cases changed (end-to-end, manual)

FR-ONESHOT-019 now leaves the service running in idle after the one-shot. Only the Then of these cases changes.

| ID | FR | UC | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|
| TC-052 | FR-ONESHOT-001, FR-ONESHOT-002, FR-ONESHOT-008, FR-ONESHOT-018, FR-ONESHOT-019, FR-ONESHOT-020, FR-ONESHOT-023, FR-FGSERVICE-005, FR-FGSERVICE-006 | UC-ONESHOT-001, UC-ONESHOT-004, UC-FGSERVICE-001 | Locator installed and force-stopped (`am force-stop com.jorge.locator`), permissions granted, Google Play services present, device outdoors | `su -c am start-foreground-service -n com.jorge.locator/.LocationService`; within 30 s the notification text changes; then `su -c cat /data/data/com.jorge.locator/files/last.json` | The locator notification says «Obteniendo la ubicación» and, within 30 s, the same notification says «Atalaya activo» and stays; `last.json` is an object with exactly `lat`, `lon`, `acc`, `ts`, `prov`, `prov` one of `gps`, `fused`, `network`, `ts` within the last minute | Locator not open and not opened since the force-stop |
| TC-053 | FR-ONESHOT-003, FR-ONESHOT-004, FR-ONESHOT-019 | UC-ONESHOT-002 | As TC-052, run once outdoors and then indoors with no GPS signal | Run the start command again and read `last.json` | Within 30 s the notification returns to «Atalaya activo» and stays; `last.json` has the five fields with `prov` `network`, or the earlier fix (same `ts` as in TC-052) if it is at most 2 minutes old | Indoor, no GPS; service already running |
| TC-054 | FR-ONESHOT-005, FR-ONESHOT-009, FR-ONESHOT-019, FR-ONESHOT-023 | UC-ONESHOT-003 | Permissions granted; device location switched off in quick settings | Run the start command and time it; read `last.json` | Within 30 s (stopwatch) the notification returns to «Atalaya activo» and stays; `last.json` is exactly `{"error":"no_fix"}`; no other notification or dialog appears | No position at all, permission granted |
| TC-056 | FR-ONESHOT-021, FR-ONESHOT-019, FR-FGSERVICE-003 | UC-ONESHOT-001 A2, UC-FGSERVICE-001 A2 | As TC-052 | Run the start command twice within 2 s | A single locator notification is visible throughout; it returns to «Atalaya activo» within 30 s of the first start; `last.json` holds one fix | Repeated start during a one-shot |
| TC-059 | FR-ONESHOT-023 | UC-ONESHOT-005 steps 4–5 | `apps/locator/README.md` on the branch | A developer reads the manual checklist | It has the steps of TC-052 and TC-054: start the service from a root shell, see the notification while the one-shot runs and see it return to «Atalaya activo», read `last.json` with root, with a fix outdoors and `{ "error": "no_fix" }` with device location off; no step says the notification disappears | — |

## Service and notification (unit, JVM; cache in a real temporary directory)

| ID | FR | UC | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|
| TC-061 | FR-FGSERVICE-001, FR-FGSERVICE-002, FR-FGSERVICE-005, FR-FGSERVICE-006, FR-FGSERVICE-012, FR-FGSERVICE-016, FR-FGSERVICE-020 | UC-FGSERVICE-001 steps 1–7 | With permissions; service not running; `last.json` holds `PREV`; high-accuracy delivers `HI` at T0+5000 | Shell command at T0; virtual time runs to T0+40000 | At T0+1000: the service is running in the foreground with type `location`, and one notification is visible with text `BUSY`. At T0+40000: `last.json` parses to the `HI` fix (`lat` 1.234567, `ts` 1000000004000, `prov` "gps"); the same notification id is visible with text `IDLE`; the service is running (never stopped) | Service not running before the command; text change keeps one id |
| TC-062 | FR-FGSERVICE-016, FR-FGSERVICE-012, FR-FGSERVICE-020 | UC-FGSERVICE-001 step 7, UC-ONESHOT-003 | With permissions; no position | Shell command at T0; virtual time to T0+40000 | At T0+29999 text is `BUSY`; at T0+30000 `last.json` is exactly `{"error":"no_fix"}`, the notification text is `IDLE` and the service is running | One-shot without fix leaves the service idle, not stopped |
| TC-063 | FR-FGSERVICE-016, FR-ONESHOT-012, FR-ONESHOT-019, FR-FGSERVICE-020 | UC-FGSERVICE-001 E1 | With permissions; the files directory is read-only and `last.json` holds `PREV`; `HI` at T0+5000 | Shell command at T0; virtual time to T0+40000 | The report is delivered with the `HI` fix; `last.json` is still `PREV`; nothing throws; the notification text is `IDLE`; the service is running | Unwritable cache: the service returns to idle instead of stopping |
| TC-064 | FR-FGSERVICE-016 | UC-FGSERVICE-001 step 7 | State at the end of TC-061 (idle, one high-accuracy request so far) | Virtual time advances another 600000 ms (10 minutes) | The location sources still count one request in total; `last.json` unchanged since T0+5000; text `IDLE`; service running | Idle requests no location and does not stop over time |
| TC-065 | FR-FGSERVICE-003, FR-FGSERVICE-006, FR-ONESHOT-021 | UC-FGSERVICE-001 A1, UC-FGSERVICE-002 A1 | With permissions; service running in idle after a boot start; `HI` at T0+5000 | Shell command at T0 | One notification id visible throughout; its text goes `IDLE` → `BUSY` → `IDLE`; `last.json` holds the `HI` fix; the foreground start was not repeated with a second notification id | Command while already running |
| TC-066 | FR-FGSERVICE-003, FR-FGSERVICE-006, FR-ONESHOT-021 | UC-FGSERVICE-001 A2 | With permissions; `HI` at T0+5000 | Shell command at T0 and again at T0+2000 | High-accuracy received one request; one report; one notification id visible; after T0+5000 text `IDLE` and service running | Repeated command during a one-shot |
| TC-067 | FR-FGSERVICE-006, FR-FGSERVICE-012 | UC-FGSERVICE-001 | First shell command at T0 ended with `HI`; high-accuracy now delivers a reading `lat` 7.5 at the next request | Second shell command after the first one ended | Text `BUSY` again during the second one-shot, `IDLE` after; `last.json` holds `lat` 7.5; still one notification id | A new command after one ended runs a new one-shot |
| TC-068 | FR-FGSERVICE-013, FR-FGSERVICE-012 | UC-FGSERVICE-001 step 3, UC-FGSERVICE-003 step 2 | With permissions; `HI` at T0+5000 | Shell command at T0; virtual time to T0+40000 | Every notification shown or updated (with `BUSY` and with `IDLE`) is on a channel of importance low, has 0 actions, no expanded content, does not show a time, and its text contains neither "1.234567" nor "1000000004000" | Checked on appearing and on each text change |
| TC-069 | FR-FGSERVICE-014 | UC-FGSERVICE-003 steps 3–5 | With permissions; service in idle | Dismissal | The notification is visible again, same id, text `IDLE`; the service is running | Idle dismissal |
| TC-070 | FR-FGSERVICE-014, FR-FGSERVICE-012 | UC-FGSERVICE-003 step 4, A1 | With permissions; `HI` at T0+5000; shell command at T0 | Dismissal at T0+2000; virtual time to T0+40000 | At T0+2001 the notification is visible with `BUSY`; after T0+5000 it is visible with `IDLE`; one id throughout | Dismissal during a one-shot keeps the current text |
| TC-071 | FR-FGSERVICE-014 | UC-FGSERVICE-003 | With permissions; service in idle | Three dismissals in a row | After each one the notification is visible with `IDLE`; one id; service running | Repeated dismissal |
| TC-072 | FR-FGSERVICE-015, FR-FGSERVICE-001 | UC-FGSERVICE-001 postconditions, UC-FGSERVICE-003 postconditions | With permissions | Boot start, then shell command with `HI`, a dismissal, a shell command with no position, and a restart in a new process | Across the whole run, the notification surface saw a single notification id and at no time more than one visible locator notification; while the service is running, exactly one is visible | No other notification from the locator |
| TC-073 | FR-FGSERVICE-016 | UC-FGSERVICE-001 A3 | With permissions; service in idle; `HI` at T0+5000 | Other starts with, in separate runs: action `STOP`, action `com.jorge.locator.STOP`, action `android.intent.action.DELETE`, extra `stop`=true; each once in idle and once during a one-shot started at T0 | In every run the service is running and one notification is visible afterwards; when it came during a one-shot, the one-shot ends with `HI` in `last.json` and text `IDLE` | No start parameter stops the service |
| TC-074 | FR-FGSERVICE-004, FR-FGSERVICE-012, FR-FGSERVICE-002, FR-FGSERVICE-020 | UC-FGSERVICE-002 steps 1–4 | With permissions; service not running; `last.json` holds `PREV`; sources would deliver `HI` if asked | Boot start; virtual time to T0+40000 | The service is running in the foreground with type `location`; one notification visible with `IDLE` (never `BUSY`); the sources counted 0 requests; `last.json` unchanged | Boot does no one-shot |
| TC-075 | FR-FGSERVICE-004 | UC-FGSERVICE-002 | With permissions; `last.json` does not exist | Boot start | `last.json` still does not exist; text `IDLE` | No cache before boot |
| TC-076 | FR-FGSERVICE-004, FR-FGSERVICE-003 | UC-FGSERVICE-002 A1 | With permissions; shell command at T0 with `HI` at T0+5000 | Boot start at T0+2000 | High-accuracy received one request; one notification id; text `BUSY` until T0+5000, then `IDLE`; `last.json` holds the `HI` fix | Boot start while a one-shot is running neither starts another nor cuts it |
| TC-077 | FR-FGSERVICE-017, FR-FGSERVICE-012, FR-FGSERVICE-020 | UC-FGSERVICE-004 steps 2–4 | With permissions; `last.json` holds `PREV`; sources would deliver `HI` if asked | Restart in a new process; virtual time to T0+40000 | The service is running with one notification visible with `IDLE`; 0 source requests; `last.json` unchanged; the start result asks Android to restart the service if it is killed again | Restart is idle, never `BUSY` |
| TC-078 | FR-FGSERVICE-017, FR-ONESHOT-010 | UC-FGSERVICE-004 A1 | With permissions; `last.json` holds `PREV`; shell command at T0, high-accuracy never answers | The process is dropped at T0+2000 (service core and its scope discarded); restart in a new process with the same files directory; virtual time to T0+40000 | `last.json` unchanged; the new process made 0 source requests; one notification visible with `IDLE` | In-flight one-shot is not resumed |
| TC-079 | FR-FGSERVICE-017 | UC-FGSERVICE-004 | With permissions; service in idle | Restart delivered twice | One notification id visible with `IDLE`; 0 source requests | Repeated restart |
| TC-080 | FR-FGSERVICE-017, FR-FGSERVICE-016 | UC-FGSERVICE-001, UC-FGSERVICE-002 | With permissions | Each start kind once: shell command, boot start, other start with action `STOP` | Every start result asks Android to restart the service after a kill | The restart policy does not depend on the start kind |

## Without permission (unit, JVM; cache in a real temporary directory)

| ID | FR | UC | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|
| TC-081 | FR-FGSERVICE-018, FR-FGSERVICE-020 | UC-FGSERVICE-005 steps 1–4 | Notifications granted, location not granted; `last.json` holds `PREV`; no position | Shell command at T0; virtual time to T0+40000 | While the one-shot runs a notification with `BUSY` is visible; when it ends `last.json` is exactly `{"error":"no_fix"}`, no locator notification is visible and the service is stopped | Missing location: notification during, stopped after |
| TC-082 | FR-FGSERVICE-018 | UC-FGSERVICE-002 E1, UC-FGSERVICE-004 E1 | Notifications granted, location not granted; `last.json` holds `PREV` | In separate runs: boot start; restart | No notification was ever shown; 0 source requests; `last.json` unchanged; the service is not running | Boot and restart without location |
| TC-083 | FR-FGSERVICE-018 | UC-FGSERVICE-005 step 4 | State at the end of TC-081 (stopped) | Dismissal notice arrives late | No notification is shown; the service stays stopped | Late event does not revive a hidden service |
| TC-084 | FR-FGSERVICE-018, FR-FGSERVICE-001 | UC-FGSERVICE-005 A2 | State at the end of TC-081; location is then granted; `HI` at the next request | Shell command | Text `BUSY` then `IDLE`; `last.json` holds the `HI` fix; the service is running with type `location` | Recovery once the permission is granted |
| TC-085 | FR-FGSERVICE-019, FR-FGSERVICE-020 | UC-FGSERVICE-005 A1 | Location granted, notifications not granted; `last.json` holds `PREV`; sources would deliver `HI` if asked | Shell command at T0; virtual time to T0+40000 | `last.json` is exactly `{"error":"no_fix"}`; the sources counted 0 requests; the service is not running at the end | Missing notifications: no location request at all |
| TC-086 | FR-FGSERVICE-019 | UC-FGSERVICE-002 E2, UC-FGSERVICE-004 E2 | Location granted, notifications not granted; `last.json` holds `PREV`; sources would deliver `HI` if asked | In separate runs: boot start; restart | 0 source requests; `last.json` unchanged; the service is not running | Boot and restart without notifications |
| TC-087 | FR-FGSERVICE-018, FR-FGSERVICE-019 | UC-FGSERVICE-005 | Neither location nor notifications granted; `last.json` holds `PREV` | Shell command; virtual time to T0+40000 | `last.json` is exactly `{"error":"no_fix"}`; 0 source requests; the service is not running | Both permissions missing |
| TC-088 | FR-FGSERVICE-018, FR-ONESHOT-012 | UC-FGSERVICE-005 E1 | Notifications granted, location not granted; files directory read-only, `last.json` holds `PREV` | Shell command; virtual time to T0+40000 | Nothing throws; `last.json` unchanged; the service is not running and no notification is visible | Unwritable cache without permission |

Status-screen rows for missing permissions («no concedido», FR-LOCSTATUS-005) stay proven by the #25 cases TC-003,
TC-005 and TC-010.

## Manifest (integration, JVM: real merged manifest and manifest fixtures)

| ID | FR | UC | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|
| TC-089 | FR-FGSERVICE-007, FR-FGSERVICE-009 | UC-FGSERVICE-007 step 3 | The merged manifest of the debug build | The manifest check runs | The declared permissions, ignoring those starting with `com.jorge.locator.`, are exactly `ACCESS_FINE_LOCATION`, `ACCESS_COARSE_LOCATION`, `ACCESS_BACKGROUND_LOCATION`, `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_LOCATION`, `INTERNET`, `ACCESS_NETWORK_STATE`, `RECEIVE_BOOT_COMPLETED`, `POST_NOTIFICATIONS` (all `android.permission.`) | Dependencies merged in; app-generated permissions allowed |
| TC-090 | FR-FGSERVICE-008, FR-FGSERVICE-009 | UC-FGSERVICE-007 step 3 | The merged manifest of the debug build | The manifest check runs | None of `CAMERA`, `RECORD_AUDIO`, `SEND_SMS`, `RECEIVE_SMS`, `READ_SMS`, `CALL_PHONE`, `READ_PHONE_STATE`, `READ_CALL_LOG`, `FOREGROUND_SERVICE_CAMERA`, `FOREGROUND_SERVICE_MICROPHONE`, `FOREGROUND_SERVICE_PHONE_CALL` is declared; no service's `foregroundServiceType` contains `camera`, `microphone` or `phoneCall` | — |
| TC-091 | FR-FGSERVICE-009, FR-FGSERVICE-007, FR-FGSERVICE-008 | UC-FGSERVICE-007 E1 | Fixture manifests, each the allowed nine plus one change: `CAMERA`; `READ_CONTACTS`; `RECORD_AUDIO`; a service with `foregroundServiceType="location\|camera"`; `RECEIVE_BOOT_COMPLETED` removed | The manifest check runs on each | Each fixture is rejected and the failure names the offending item (`CAMERA`, `READ_CONTACTS`, `RECORD_AUDIO`, `camera`, missing `RECEIVE_BOOT_COMPLETED`) | Extra, forbidden, forbidden service type, missing permission |
| TC-092 | FR-FGSERVICE-007, FR-FGSERVICE-009 | UC-FGSERVICE-007 step 3 | Fixture: the allowed nine plus `com.jorge.locator.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION` | The manifest check runs | Accepted | App-generated permission is the only exception |
| TC-093 | FR-FGSERVICE-009 | UC-FGSERVICE-007 E1 | The merged-manifest path does not exist | The manifest check runs | The test fails with a message naming the missing file; it is not skipped | A missing manifest never passes |
| TC-094 | FR-FGSERVICE-002, FR-FGSERVICE-004 | UC-FGSERVICE-002 step 1 | The merged manifest of the debug build | Read its components | `.LocationService` declares a `foregroundServiceType` containing `location`; a receiver of the app handles `android.intent.action.BOOT_COMPLETED` | Boot entry point and service type declared |

## End-to-end on the device (manual checklist)

Reference device (Android 14) with root; commands from `adb shell`, with `su -c` where shown.

| ID | FR | UC | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|
| TC-095 | FR-FGSERVICE-021, FR-FGSERVICE-011 | UC-FGSERVICE-006 | Locator freshly installed, no permission granted | Run the README's grant, policy-fix and check commands with root | The check command shows fine, coarse and background location and notifications granted and fixed by policy; in Android settings the app's permission toggles cannot be changed | Fresh install |
| TC-096 | FR-FGSERVICE-002, FR-FGSERVICE-005, FR-FGSERVICE-006, FR-FGSERVICE-012, FR-FGSERVICE-013, FR-FGSERVICE-011 | UC-FGSERVICE-001 | TC-095 done; locator force-stopped; `last.json` content noted | `su -c am start-foreground-service -n com.jorge.locator/.LocationService`; during the one-shot `su -c dumpsys activity services com.jorge.locator` | `dumpsys` shows `.LocationService` as a foreground service with type `location`; the notification says «Obteniendo la ubicación», then «Atalaya activo» and stays; no sound, vibration or heads-up at either moment; expanding the notification shows nothing more and it has no buttons; `last.json` changed | Phone unmuted and vibration on |
| TC-097 | FR-FGSERVICE-003, FR-FGSERVICE-015 | UC-FGSERVICE-001 A1 | Service running in idle | Run the start command again; open the notification shade | Exactly one locator notification is visible; `dumpsys` lists one `.LocationService` record | Already running |
| TC-098 | FR-FGSERVICE-014, FR-FGSERVICE-011 | UC-FGSERVICE-003 | Service running in idle | Swipe the notification away (on Android 14 an ongoing foreground notification can be dismissed) | Within 2 s the notification «Atalaya activo» is back; no sound or vibration | Dismissal |
| TC-099 | FR-FGSERVICE-016, FR-FGSERVICE-011 | UC-FGSERVICE-003 A2 | Service running in idle | Long-press and expand the notification; open the status screen; `su -c am start-foreground-service -n com.jorge.locator/.LocationService -a STOP` | The notification and the status screen have no stop button or action; after the `-a STOP` command the notification is still visible | Intent action does not stop it |
| TC-100 | FR-FGSERVICE-017, FR-FGSERVICE-011 | UC-FGSERVICE-004 | Service running in idle; `last.json` content noted | `su -c kill -9 $(pidof com.jorge.locator)`, then wait up to 60 s | The notification «Atalaya activo» returns without any command (Android may delay the restart; the wait limit is 60 s); `last.json` identical to the noted content | Process killed, not force-stopped |
| TC-101 | FR-FGSERVICE-004, FR-FGSERVICE-001, FR-FGSERVICE-011 | UC-FGSERVICE-002 | Permissions granted; `last.json` content noted | `su -c reboot`; unlock; do not open the locator | The notification «Atalaya activo» is visible; `last.json` identical to the noted content | Boot without opening the app |
| TC-102 | FR-FGSERVICE-018 | UC-FGSERVICE-005 | `su -c pm revoke com.jorge.locator android.permission.ACCESS_FINE_LOCATION` and the same for `ACCESS_COARSE_LOCATION` (after clearing the policy fix) | Run the start command; read `last.json` with root; open the status screen | «Obteniendo la ubicación» visible while it runs, then no locator notification; `last.json` is exactly `{"error":"no_fix"}`; the status screen shows «Ubicación precisa: no concedido» | No location permission |
| TC-103 | FR-FGSERVICE-019 | UC-FGSERVICE-005 A1 | Location granted; `su -c pm revoke com.jorge.locator android.permission.POST_NOTIFICATIONS` | Run the start command; read `last.json`; `dumpsys activity services com.jorge.locator`; open the status screen | `last.json` is exactly `{"error":"no_fix"}`; `dumpsys` shows no running `.LocationService`; the status screen shows «Notificaciones: no concedido» | No notifications permission |
| TC-104 | FR-FGSERVICE-008, FR-FGSERVICE-011 | UC-FGSERVICE-006 step 5 | Locator installed | Open Android settings › Apps › the locator › Permissions; `su -c dumpsys package com.jorge.locator` | No camera, microphone, SMS or phone permission is listed; the requested permissions in `dumpsys package` are the nine of FR-FGSERVICE-007 (plus `com.jorge.locator.` ones) | — |

## Documentation and build

| ID | FR | UC | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|
| TC-105 | FR-FGSERVICE-010 | UC-FGSERVICE-007 step 1 | `apps/locator/README.md` on the branch | A developer reads it | It says the service is always on with a visible, silent notification («Atalaya activo» / «Obteniendo la ubicación») that returns when dismissed; it starts at boot and restarts after a process kill; there is no way to stop it; the start command from a root shell and reading `last.json`; behaviour without location or notifications permission; the nine declared permissions | — |
| TC-106 | FR-FGSERVICE-021 | UC-FGSERVICE-006 steps 2–4 | `apps/locator/README.md` on the branch | A developer reads it | It gives exact root commands to grant fine, coarse and background location and `POST_NOTIFICATIONS` to `com.jorge.locator`, to mark them fixed by policy, and to check their state; it says applying them is the job of deployment and the agent (#3); no hostnames, fingerprints or credentials | — |
| TC-107 | FR-FGSERVICE-011 | UC-FGSERVICE-007 step 5 | `apps/locator/README.md` on the branch | A developer reads the manual checklist | It has the steps of TC-095 to TC-101 and TC-104: apply the permission commands and see they cannot be revoked; start from a root shell and see `BUSY` then `IDLE` with no sound, vibration or heads-up; dismiss and see it return; no stop button or action; kill the process and see it return with `last.json` unchanged; reboot and see `IDLE` without opening the app; request a fix and read `last.json` with root; no camera, microphone, SMS or phone permission | — |
| TC-108 | FR-FGSERVICE-009, FR-FGSERVICE-020 | UC-FGSERVICE-007 step 2, E2, E3 | The branch, no device or emulator attached | `apps/locator/gradlew -p apps/locator --offline assembleDebug lintDebug testDebugUnitTest` | It succeeds; the test report includes TC-061…TC-094 and the #25/#26 JVM cases; each of TC-061…TC-088 takes under 5 s of real time (virtual time only); tests and README contain only fake values | No device |

## Coverage

| FR | Cases |
|---|---|
| FR-FGSERVICE-001 | TC-061, TC-072, TC-084, TC-101 |
| FR-FGSERVICE-002 | TC-061, TC-074, TC-094, TC-096 |
| FR-FGSERVICE-003 | TC-056, TC-065, TC-066, TC-076, TC-097 |
| FR-FGSERVICE-004 | TC-074, TC-075, TC-076, TC-094, TC-101 |
| FR-FGSERVICE-005 | TC-052, TC-061, TC-096 |
| FR-FGSERVICE-006 | TC-052, TC-061, TC-065, TC-066, TC-067, TC-096 |
| FR-FGSERVICE-007 | TC-089, TC-091, TC-092, TC-104 |
| FR-FGSERVICE-008 | TC-090, TC-091, TC-104 |
| FR-FGSERVICE-009 | TC-089, TC-090, TC-091, TC-092, TC-093, TC-108 |
| FR-FGSERVICE-010 | TC-105 |
| FR-FGSERVICE-011 | TC-095, TC-096, TC-098, TC-099, TC-100, TC-101, TC-104, TC-107 |
| FR-FGSERVICE-012 | TC-061, TC-062, TC-067, TC-068, TC-070, TC-074, TC-077, TC-096 |
| FR-FGSERVICE-013 | TC-068, TC-096 |
| FR-FGSERVICE-014 | TC-069, TC-070, TC-071, TC-098 |
| FR-FGSERVICE-015 | TC-072, TC-097 |
| FR-FGSERVICE-016 | TC-061, TC-062, TC-063, TC-064, TC-073, TC-080, TC-099 |
| FR-FGSERVICE-017 | TC-077, TC-078, TC-079, TC-080, TC-100 |
| FR-FGSERVICE-018 | TC-081, TC-082, TC-083, TC-084, TC-087, TC-088, TC-102 |
| FR-FGSERVICE-019 | TC-085, TC-086, TC-087, TC-103 |
| FR-FGSERVICE-020 | TC-061, TC-062, TC-063, TC-074, TC-077, TC-081, TC-085, TC-108 |
| FR-FGSERVICE-021 | TC-095, TC-106 |
| FR-ONESHOT-012 | TC-049, TC-050, TC-063, TC-088 |
| FR-ONESHOT-019 | TC-052, TC-053, TC-054, TC-056, TC-063 |

Flows: shell command (UC-FGSERVICE-001) end to end by TC-052, TC-096, TC-097 and at JVM level by TC-061–TC-068,
TC-073; boot (UC-FGSERVICE-002) by TC-101 and TC-074–TC-076; notification dismissed (UC-FGSERVICE-003) by TC-098,
TC-099 and TC-069–TC-072; process killed (UC-FGSERVICE-004) by TC-100 and TC-077–TC-080; without permissions
(UC-FGSERVICE-005) by TC-102, TC-103 and TC-081–TC-088; permissions deployment (UC-FGSERVICE-006) by TC-095, TC-104,
TC-106; verification (UC-FGSERVICE-007) by TC-089–TC-094, TC-105, TC-107, TC-108.
