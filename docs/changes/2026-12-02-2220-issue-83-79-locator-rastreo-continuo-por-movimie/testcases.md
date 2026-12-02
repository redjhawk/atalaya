# Test cases: issue #83, locator continuous tracking by movement

Specification: `docs/specifications/locator-tracking/functional.md` (FR-TRACKING-001…024), which corrects
FR-FGSERVICE-007 (manifest permissions), the idle text of FR-FGSERVICE-012 and the #30 rule "idle requests no
location". Use cases: UC-TRACKING-001…007. Decisions: ADR 0005, ADR 0006.

The locator catalogues of #25, #26, #27 and #30 hold TC-001…TC-110; the server (#65) and agent (#82) catalogues hold
TC-111…TC-125. This change redefines some #30 cases (section "Existing cases changed") and adds TC-126 onwards.

## Levels and boundaries

- **Integration (JVM)**: `apps/locator/app/src/test/`, run by `testDebugUnitTest`, without device, emulator or
  Robolectric. The location service core runs with the real offline queue and sender over a real temporary files
  directory (JUnit `TemporaryFolder`), a real OkHttp client and the local test server (OkHttp `MockWebServer`, answering
  echo `200` unless the case says otherwise), and the real `last.json` cache in the same directory. Start events are
  those of the #30 catalogue: **shell command**, **boot start**, **restart** (new process, no intent), **dismissal**,
  **other start**; **fix command** is `REQUEST_LOCATION` from the command channel (#31).
- **Boundaries faked in JVM tests** (and only these):
  - **activity recognition**: the test reports an activity (`STILL`, `WALKING`, `IN_VEHICLE`, `UNKNOWN`), or makes it
    unavailable (no `ACTIVITY_RECOGNITION` permission, or no Google Play services);
  - **tracking location provider**: records every location request the locator opens and closes, with its kind
    (`balanced` with Google Play services, platform `network` without them, or `high-accuracy`), interval and minimum
    distance; whether the passive listener is registered; it delivers **active readings** to the open request and
    **passive readings** to the passive listener. "Active requests" means the open requests that are not the passive
    listener;
  - the **one-shot location source** of #26/#30 (`FakeLocationSource`: high-accuracy, last known, network), with its
    request counters;
  - the **notification surface**, **permission state**, **connectivity**, **clock and virtual time** (nothing sleeps;
    "at T0+X" means virtual time advanced to T0+X), battery and network state, as in #27 and #30.
- **What the test server sees**: each request it receives, with the clock time of arrival; "server fixes" means the
  fixes of all requests, keyed by client id, without the `id` field when compared by value.
- **End-to-end (manual, on the device)**: walking, `dumpsys location`, `logcat`, reboot and the panel map cannot be
  driven from the JVM. These cases are the manual checklist of `apps/locator/README.md`; the verify stage has no surface
  for them (`no-feature-path.md`).
- **Documentation and review check**: README content and fake values, checked by reading the files at review.

## Example values (all fake)

- `T0` = 1000000000000 ms. Minutes: 1 min = 60000 ms, 5 min = 300000 ms, 1 h = 3600000 ms.
- `IDLE` = «Rastreo activo»; `BUSY` = «Obteniendo la ubicación»; `OLD` = «Atalaya activo».
- `PREV`: `last.json` before each case, `{"lat":-1.5,"lon":-2.5,"acc":20.0,"ts":999999910000,"prov":"fused"}`.
  "Unchanged" means byte-identical to `PREV`.
- `HI`: the one-shot high-accuracy reading of #26 (`lat` 1.234567, `prov` "gps", `ts` 1000000004000), delivered
  5000 ms after the one-shot asks.
- Positions on a fake grid (no real place): `Pk` = (`lat` 10.0 + 0.0005·k, `lon` 20.0), so `P0`…`P5` are
  (10.0, 20.0), (10.0005, 20.0), (10.001, 20.0), (10.0015, 20.0), (10.002, 20.0), (10.0025, 20.0). Consecutive `Pk` are
  about 55.6 m apart. `NEAR0` = (10.0004, 20.0), about 44.5 m from `P0`. `FAR1` = (10.0009, 20.0), about 44.5 m from
  `P1` and about 100 m from `P0`.
- A reading "`Pk` at t" has `acc` 25.0, `prov` "fused" (active) or "gps" (passive), and reading time t; its wire fix
  is `{"lat":…,"lon":…,"acc":25.0,"ts":t,"prov":…}`.
- "With permissions": fine and coarse location and notifications granted; "with recognition": activity recognition
  available. Network available and the device API address configured unless the case says otherwise.

## Existing cases changed

| ID | Change |
|---|---|
| TC-061…TC-084 (#30, JVM) | Every Then that says `IDLE` now expects «Rastreo activo» (FR-TRACKING-024). Text `BUSY` is unchanged. |
| TC-064 (#30) | Then becomes: the one-shot source still counts one high-accuracy request in total and no further request after idle (three requests in total: the one-shot's high-accuracy, last-known and network); `last.json` unchanged since T0+5000; text `IDLE`; service running. The rule "idle requests no location" no longer holds: the tracking request of TC-126 is open (FR-TRACKING-001). |
| TC-074, TC-077, TC-078, TC-079 (#30) | "0 source requests" means the one-shot source counted 0 requests; the tracking request opens as in TC-126. |
| TC-052…TC-054, TC-056, TC-096, TC-098, TC-100, TC-101 (manual) | Where they expect «Atalaya activo» they expect «Rastreo activo». |
| TC-089, TC-091, TC-092 (#30, manifest) | The allowed list has ten permissions: the nine of FR-FGSERVICE-007 plus `android.permission.ACTIVITY_RECOGNITION` (TC-159, TC-160). |
| TC-104 (manual) | `dumpsys package` lists the ten permissions of TC-159. |
| TC-105, TC-107 (README) | The README names «Rastreo activo» as the idle text (TC-170). |

## Always on, start and notification (integration, JVM)

| ID | FR | UC | Level | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|---|
| TC-126 | FR-TRACKING-002, FR-TRACKING-004, FR-TRACKING-020 | UC-TRACKING-005 steps 1–3, UC-TRACKING-001 step 2 | Integration (JVM) | With permissions, with recognition, Google Play services present; no activity reported yet; service not running | In separate runs: boot start; restart; shell command (one-shot source never answers) | Right after the start: exactly one active request, kind `balanced`, interval at most 300000 ms, minimum distance 50 m; the passive listener is registered; no active request of kind `high-accuracy` is ever opened by tracking | Three start kinds; no activity data yet counts as moving |
| TC-127 | FR-TRACKING-004 | UC-TRACKING-001 A1 | Integration (JVM) | With permissions; no Google Play services (recognition unavailable) | Boot start; virtual time to T0+3600000 | Throughout: exactly one active request, kind platform `network`, interval at most 300000 ms, minimum distance 50 m | Fallback provider |
| TC-128 | FR-TRACKING-003 | UC-TRACKING-005 E1 | Integration (JVM) | In separate runs: location not granted; notifications not granted; neither granted | Boot start, restart and shell command each; virtual time to T0+40000 | The tracking provider recorded 0 requests and the passive listener was never registered; the test server received no fix from tracking; the service is not running at the end | Each missing permission and each start kind |
| TC-129 | FR-TRACKING-001 | UC-TRACKING-005 step 6, UC-TRACKING-006 step 6 | Integration (JVM) | With permissions, with recognition; running after boot start | In order: other start with action `STOP`, other start with action `com.jorge.locator.STOP`, other start with extra `stop`=true, a dismissal, a shell command with `HI`; virtual time to T0+40000 | After each event the active `balanced` request is still open with the same interval and distance, and the passive listener is registered; an active reading `P1` delivered at T0+40000 reaches the test server | No start parameter, dismissal or one-shot pauses tracking |
| TC-130 | FR-TRACKING-024, FR-TRACKING-020 | UC-TRACKING-001 step 1, UC-TRACKING-002 step 6, UC-TRACKING-005 step 4 | Integration (JVM) | With permissions, with recognition | Boot start; report `STILL` at T0+60000 and a stop reading `P0` at T0+61000; report `WALKING` at T0+120000 | At T0+1000, T0+62000 and T0+121000 one notification is visible with text `IDLE`; no notification shown or updated during the whole run has text `OLD`; one notification id throughout | Same text still and moving |
| TC-131 | FR-TRACKING-024 | UC-TRACKING-006 steps 2, 5 | Integration (JVM) | With permissions, with recognition; running after boot start | Shell command at T0+10000 with `HI` 5000 ms later; virtual time to T0+40000 | Text sequence of the one notification id: `IDLE` → `BUSY` (at T0+10000) → `IDLE` (at T0+15000) | One-shot during tracking |
| TC-132 | FR-TRACKING-024 | UC-TRACKING-005 A3 | Integration (JVM) | With permissions, with recognition; running, `STILL` reported and stop point done | Dismissal, three times in a row | After each one the notification is visible again with `IDLE`, same id; still 0 active requests | Dismissal while still |

## In motion (integration, JVM)

| ID | FR | UC | Level | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|---|
| TC-133 | FR-TRACKING-005, FR-TRACKING-013, FR-TRACKING-014, FR-TRACKING-020 | UC-TRACKING-001 steps 3–6 | Integration (JVM) | With permissions; boot start at T0; network available | Active reading `P0` with reading time T0+59000, delivered at T0+60000 | At T0+60000 (no virtual time advanced) the test server has received one request whose `fixes` is one element equal, without `id`, to `{"lat":10.0,"lon":20.0,"acc":25.0,"ts":1000000059000,"prov":"fused"}`, with a client id matching `^[A-Za-z0-9_-]{1,64}$`, and whose `samples` is empty or absent; afterwards the queue count is 0 | `ts` is the reading time, not the delivery time; no sample with a tracking point |
| TC-134 | FR-TRACKING-005, FR-TRACKING-006, FR-TRACKING-014 | UC-TRACKING-001 step 7 | Integration (JVM) | With permissions, recognition reporting `WALKING`; boot start at T0 | Active readings `P1`…`P5` delivered at T0+240000, T0+480000, T0+720000, T0+960000, T0+1200000 (each with that reading time); virtual time to T0+1200000 | The server fixes are exactly 5, with `ts` 1000000240000, 1000000480000, 1000000720000, 1000000960000, 1000001200000 and `lat` 10.0005, 10.001, 10.0015, 10.002, 10.0025; each arrived at the server at its own `ts` (0 ms later, at most 60000 ms); the 5 client ids are distinct | 20-min walk gives at least 4 points |
| TC-135 | FR-TRACKING-005 | UC-TRACKING-001 step 7 | Integration (JVM) | With permissions; boot start; active reading `P0` at T0+60000 stored | Active reading `NEAR0` at T0+120000, then `P1` at T0+180000 | The server fixes are `P0` and `P1` only (`lat` 10.0 and 10.0005); `NEAR0` (`lat` 10.0004) never reaches the server and the queue count is 0 | Active reading under 50 m from the previous point |
| TC-136 | FR-TRACKING-012 | UC-TRACKING-001 E1, UC-TRACKING-003 E1 | Integration (JVM) | With permissions; boot start at T0 | Active readings at `P0` positions, one per run, with: `prov` "passive"; `prov` ""; `lat` 91.0; `lon` 181.0; `acc` -1.0; `lat` NaN. In another run three valid readings `P0`, `P1`, `P2` with `prov` "gps", "fused", "network" | Invalid runs: the server received no fix and the queue count is 0. Valid run: three server fixes with `prov` "gps", "fused", "network" in that order | Each provider and each invalid field |
| TC-137 | FR-TRACKING-013 | UC-TRACKING-001 E2 | Integration (JVM) | With permissions; boot start; the server answers `503` to the first request, then echo `200` | Active reading `P0` at T0+60000; virtual time to T0+600000 | The server received `P0` at least twice, every time with the same client id; at the end the queue count is 0 | Server not confirming; retry with the same id |
| TC-138 | FR-TRACKING-013 | UC-TRACKING-001 E2 | Integration (JVM) | With permissions; boot start; the server answers `400` | Active reading `P0` at T0+60000; virtual time to T0+600000 | The server received exactly one request; the queue count is 0 | Rejected batch is dropped |

## Still and resuming (integration, JVM)

| ID | FR | UC | Level | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|---|
| TC-139 | FR-TRACKING-007, FR-TRACKING-008, FR-TRACKING-020 | UC-TRACKING-002 steps 1–5 | Integration (JVM) | With permissions, with recognition; boot start; active reading `P0` at T0+60000 stored | Report `STILL` at T0+100000; the stop request receives `NEAR0` with reading time T0+103000 at T0+103000; virtual time to T0+3700000 (1 h later) | At T0+100000 the open request is of kind `balanced` (never `high-accuracy`); the server fixes are `P0` then `NEAR0` (`lat` 10.0004, `ts` 1000000103000); from T0+103000 to T0+3700000 there are 0 active requests and the passive listener stays registered; no other fix reaches the server | Stop point stored although under 50 m; one hour still |
| TC-140 | FR-TRACKING-007, FR-TRACKING-008, FR-TRACKING-020 | UC-TRACKING-002 E1 | Integration (JVM) | With permissions, with recognition; boot start; `P0` stored at T0+60000 | Report `STILL` at T0+100000; the stop request never answers; a late active reading `P1` is offered at T0+131000 | At T0+129999 one active request is open; at T0+130000 there are 0 active requests; the server fixes are `P0` only; the queue count is 0 | No reading within 30 s of the clock; late reading ignored |
| TC-141 | FR-TRACKING-007 | UC-TRACKING-002 step 3 | Integration (JVM) | As TC-140 | Report `STILL` at T0+100000; the stop request receives `P1` at T0+129999 | The server fixes are `P0` and `P1`; at T0+129999 there are 0 active requests | Reading 1 ms before the limit is used |
| TC-142 | FR-TRACKING-007, FR-TRACKING-008 | UC-TRACKING-002 step 5 | Integration (JVM) | With permissions, with recognition; still after TC-139 | Report `STILL` again at T0+200000 and T0+300000 | No new request is opened (0 active requests throughout); no new server fix | Repeated `STILL` gives no second stop point |
| TC-143 | FR-TRACKING-009, FR-TRACKING-004, FR-TRACKING-020 | UC-TRACKING-002 steps 7–8 | Integration (JVM) | With permissions, with recognition; still after TC-139 | In separate runs report `WALKING`, `IN_VEHICLE` or `UNKNOWN` at T0+3700000; then active reading `P2` at T0+3760000 | Right after the report exactly one active request is open, kind `balanced`, interval at most 300000 ms, minimum distance 50 m; `P2` reaches the server | Any activity other than `STILL` resumes |
| TC-144 | FR-TRACKING-007, FR-TRACKING-009 | UC-TRACKING-002 postconditions | Integration (JVM) | With permissions, with recognition; boot start | `STILL` at T0+60000 with stop reading `P0`; `WALKING` at T0+120000 with active `P1` at T0+180000; `STILL` at T0+240000 with stop reading `FAR1` | Server fixes in order `P0`, `P1`, `FAR1`; after T0+240000 0 active requests | Two stops, one stop point each |
| TC-145 | FR-TRACKING-010, FR-TRACKING-020 | UC-TRACKING-001 A2, UC-TRACKING-002 A1, A2 | Integration (JVM) | With permissions; in separate runs: recognition unavailable for lack of permission; no Google Play services | Boot start; the test also tries to report `STILL` at T0+60000; virtual time to T0+3600000 | From T0 to T0+3600000 exactly one active request stays open (kind `balanced` without permission, platform `network` without Google Play services); no stop request is opened | Never still without recognition |
| TC-146 | FR-TRACKING-010 | UC-TRACKING-002 A2 | Integration (JVM) | With permissions, recognition unavailable for lack of permission; running after boot start | `ACTIVITY_RECOGNITION` is granted; restart in a new process; report `STILL` with stop reading `P0` | After the stop reading there are 0 active requests and `P0` reached the server | Permission granted later is used from the next start |

## Passive readings (integration, JVM)

| ID | FR | UC | Level | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|---|
| TC-147 | FR-TRACKING-011, FR-TRACKING-020 | UC-TRACKING-003 steps 1–5 | Integration (JVM) | With permissions, recognition `WALKING`; `P0` stored at T0+60000 | Passive reading `P1` (`prov` "gps") at T0+70000; passive `FAR1` at T0+80000 | The server fixes are `P0` and `P1` (`prov` "gps", `ts` 1000000070000); `FAR1` is not sent (44.5 m from `P1`, although about 100 m from `P0`) | Distance from the last stored point, not an older one |
| TC-148 | FR-TRACKING-011, FR-TRACKING-008, FR-TRACKING-020 | UC-TRACKING-003 step 6 | Integration (JVM) | With permissions, with recognition; still with stop point `P0` (as TC-139, `P0` as stop reading) | Passive `NEAR0` at T0+200000, passive `P1` at T0+300000 | The server fixes after the stop point are `P1` only; 0 active requests throughout | Passive while still keeps no active request |
| TC-149 | FR-TRACKING-011 | UC-TRACKING-003 A1 | Integration (JVM) | With permissions; boot start; no point stored; the active request delivers nothing | Passive `P0` at T0+30000, then passive `P0` again at T0+30000 | The server fixes are one `P0` only | First passive without previous point; duplicate passive at the same instant |
| TC-150 | FR-TRACKING-012 | UC-TRACKING-003 E1 | Integration (JVM) | With permissions; `P0` stored | Passive readings at `P2` with `prov` "passive", then with `acc` -1.0 | No new server fix | Invalid passive readings |

## Without network (integration, JVM)

| ID | FR | UC | Level | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|---|
| TC-151 | FR-TRACKING-015, FR-TRACKING-013, FR-TRACKING-020 | UC-TRACKING-004 steps 1–4 | Integration (JVM) | With permissions; boot start; network lost at T0 | Active readings `P1`, `P2`, `P3` at T0+240000, T0+480000, T0+720000; network comes back at T0+800000 | Until T0+800000 the server received no request and the queue count is 3; after the network returns the server fixes are `P1`, `P2`, `P3` in that order (oldest first), each client id once, and the queue count is 0 | Points wait in the queue; order kept |
| TC-152 | FR-TRACKING-015, FR-TRACKING-013 | UC-TRACKING-004 A1 | Integration (JVM) | As TC-151 before the network returns; the server answers the first request by reading it and closing without answering, then echo `200` | Network comes back; virtual time to T0+1400000 | Every request the server received carried client ids from the same set of 3; the set of distinct client ids received is exactly 3; the queue count is 0 | Lost confirmation, resend without new ids |
| TC-153 | FR-TRACKING-013, FR-TRACKING-015 | UC-TRACKING-004 A2 | Integration (JVM) | As TC-151 before the network returns | Restart in a new process over the same files directory (network still lost); then network comes back | The server fixes are `P1`, `P2`, `P3` | Queue persists across process death |

## One-shot and cache (integration, JVM)

| ID | FR | UC | Level | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|---|
| TC-154 | FR-TRACKING-016, FR-TRACKING-001, FR-TRACKING-020 | UC-TRACKING-006 steps 1–6, A1 | Integration (JVM) | With permissions, recognition `WALKING`; running after boot start; `last.json` is `PREV` | In separate runs: shell command; fix command (`REQUEST_LOCATION`) at T0+10000 with `HI` 5000 ms later | The one-shot source counted one high-accuracy request; the server received exactly one request carrying `HI` as a fix together with a sample; no other request carries `lat` 1.234567; `last.json` holds the `HI` fix; the `balanced` tracking request was open before, during and after the one-shot | One-shot fix is not also a tracking point |
| TC-155 | FR-TRACKING-016, FR-TRACKING-001 | UC-TRACKING-006 step 6 | Integration (JVM) | With permissions, with recognition; still with stop point done | Shell command at T0+200000 with `HI` 5000 ms later | The one-shot source counted one high-accuracy request and `last.json` holds `HI`; from T0+205000 there are 0 tracking active requests; a passive `P3` at T0+300000 still reaches the server | One-shot while still; tracking stays still |
| TC-156 | FR-TRACKING-017, FR-TRACKING-020 | UC-TRACKING-001 postconditions | Integration (JVM) | With permissions, with recognition; `last.json` is `PREV` | Boot start; active `P0`, `P1`; passive `P2`; `STILL` with stop reading `P3`; virtual time to T0+600000 | Four fixes reached the server; `last.json` is unchanged (`PREV`) | No tracking point touches the cache |
| TC-157 | FR-TRACKING-017, FR-TRACKING-016 | UC-TRACKING-006 A2 | Integration (JVM) | With permissions; running; `last.json` is `PREV` | Shell command at T0+10000 with `HI` at T0+15000; active `P1` at T0+12000 | `P1` reached the server; `last.json` holds the `HI` fix (`lat` 1.234567), not `P1` | Tracking point during a one-shot |

## Logs (integration, JVM)

| ID | FR | UC | Level | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|---|
| TC-158 | FR-TRACKING-018 | UC-TRACKING-001 step 9, UC-TRACKING-003 postconditions | Integration (JVM) | With permissions, with recognition; standard output and error captured; any log seam of the locator captured | The run of TC-156, plus a one-shot with `HI` and one invalid reading (`lat` 91.0) | The captured text contains none of "10.0005", "10.001", "10.0015", "20.0", "1.234567", "2.345678", "91.0" | Active, passive, stop, one-shot and rejected readings |

## Manifest (integration, JVM: real merged manifest and fixtures)

| ID | FR | UC | Level | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|---|
| TC-159 | FR-TRACKING-019, FR-TRACKING-020 | UC-TRACKING-007 step 3 | Integration (JVM) | The merged manifest of the debug build | The manifest check runs | The declared permissions, ignoring those starting with `com.jorge.locator.`, are exactly `ACCESS_FINE_LOCATION`, `ACCESS_COARSE_LOCATION`, `ACCESS_BACKGROUND_LOCATION`, `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_LOCATION`, `INTERNET`, `ACCESS_NETWORK_STATE`, `RECEIVE_BOOT_COMPLETED`, `POST_NOTIFICATIONS`, `ACTIVITY_RECOGNITION` (all `android.permission.`) | Dependencies merged in (e.g. Play services libraries) add nothing else |
| TC-160 | FR-TRACKING-019 | UC-TRACKING-007 E3 | Integration (JVM) | Fixtures, each the allowed ten plus one change: `CAMERA`; `READ_CONTACTS`; `com.google.android.gms.permission.ACTIVITY_RECOGNITION`; `ACTIVITY_RECOGNITION` removed | The manifest check runs on each | Each fixture is rejected and the failure names the offending item | Extra, look-alike, missing |
| TC-161 | FR-TRACKING-019 | UC-TRACKING-007 step 3 | Integration (JVM) | Fixture: exactly the allowed ten | The manifest check runs | Accepted | — |

## End-to-end on the device (manual checklist)

Reference device (Android 14) with root, `ACTIVITY_RECOGNITION` granted by the agent (#82), panel open on today's map.

| ID | FR | UC | Level | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|---|
| TC-162 | FR-TRACKING-004, FR-TRACKING-005, FR-TRACKING-006, FR-TRACKING-014, FR-TRACKING-023 | UC-TRACKING-001 | End-to-end | Network on; note the clock time when starting | Walk 20 min outdoors; reload today's map every few minutes | At the end at least 4 new points are on today's trace; each one appeared on a reload at most 1 min after the time shown for it | Real walk |
| TC-163 | FR-TRACKING-007, FR-TRACKING-008, FR-TRACKING-023 | UC-TRACKING-002 | End-to-end | After a walk | Leave the device on a table for 1 h; `su -c dumpsys location` at about 2 min, 30 min and 60 min | One new point near the table appears; none of the three `dumpsys location` outputs lists an active request of `com.jorge.locator` (a passive one may appear) | Still for 1 h |
| TC-164 | FR-TRACKING-009, FR-TRACKING-023 | UC-TRACKING-002 steps 7–8 | End-to-end | State at the end of TC-163 | Pick the device up and walk 10 min; `su -c dumpsys location` | `dumpsys` lists an active request of `com.jorge.locator`; new points appear on the map | Resume |
| TC-165 | FR-TRACKING-015, FR-TRACKING-023 | UC-TRACKING-004 | End-to-end | Airplane mode on, Wi-Fi off | Walk 15 min; open the status screen; switch airplane mode off; reload the map | The status screen shows «Elementos en cola» above 0 during the walk; after the network returns the points of the walk appear, each once (no two points with the same time) | No network |
| TC-166 | FR-TRACKING-002, FR-TRACKING-023 | UC-TRACKING-005 | End-to-end | Locator not opened | `su -c reboot`; unlock without opening the locator; walk 10 min | New points appear on the map | Boot |
| TC-167 | FR-TRACKING-018, FR-TRACKING-023 | UC-TRACKING-001 step 9 | End-to-end | During TC-162 | `adb logcat --pid=$(adb shell pidof com.jorge.locator)` saved to a file; search it for the latitude and longitude digits of a point shown on the map | No coordinate is found | Logcat |
| TC-168 | FR-TRACKING-024, FR-TRACKING-023 | UC-TRACKING-006, UC-TRACKING-005 | End-to-end | Service running | Look at the notification while still and while walking; run `su -c am start-foreground-service -n com.jorge.locator/.LocationService` | Still and walking: «Rastreo activo»; during the fix: «Obteniendo la ubicación»; then «Rastreo activo» again; «Atalaya activo» never appears | Notification text |
| TC-169 | FR-TRACKING-001 | UC-TRACKING-005 step 6 | End-to-end | Service running | Expand the notification; open the status screen; look in the app for any setting | No button, action or setting pauses or stops tracking | No switch |

## Documentation and build

| ID | FR | UC | Level | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|---|
| TC-170 | FR-TRACKING-022 | UC-TRACKING-007 step 1 | Review | `apps/locator/README.md` on the branch | A developer reads it | It describes: tracking always on with no way to switch it off; still and moving from activity recognition; the moving request (balanced, at most 5 min, 50 m; platform network without Google Play services); the stop point; no active request while still; passive readings; sending through the offline queue; `ACTIVITY_RECOGNITION` granted by the agent; idle notification text «Rastreo activo» and nowhere «Atalaya activo» | — |
| TC-171 | FR-TRACKING-023 | UC-TRACKING-007 step 5 | Review | `apps/locator/README.md` on the branch | A developer reads the manual checklist | It has the steps of TC-162, TC-163, TC-165, TC-166, TC-167 and TC-168; the #30 steps that named «Atalaya activo» name «Rastreo activo» | — |
| TC-172 | FR-TRACKING-021 | UC-TRACKING-007 step 4 | Review | The test sources and README on the branch | A reviewer reads every coordinate in them | Every coordinate is one of the fake values of this catalogue or earlier catalogues (`Pk` grid at 10.0/20.0, `HI`, `PREV`, #27 reports); no hostname, fingerprint or credential | Fake data only |
| TC-173 | FR-TRACKING-020, FR-TRACKING-021 | UC-TRACKING-007 steps 2–3, E1, E2 | Build | The branch, no device or emulator attached | `apps/locator/gradlew -p apps/locator --offline assembleDebug lintDebug testDebugUnitTest` | It succeeds; the report includes TC-126…TC-161 and the earlier JVM cases; each of TC-126…TC-158 takes under 5 s of real time (virtual time only, including the 1 h and 30 s waits) | No device, no real waiting |

## Coverage

| FR | Cases |
|---|---|
| FR-TRACKING-001 | TC-129, TC-154, TC-155, TC-169 |
| FR-TRACKING-002 | TC-126, TC-166 |
| FR-TRACKING-003 | TC-128 |
| FR-TRACKING-004 | TC-126, TC-127, TC-143, TC-162 |
| FR-TRACKING-005 | TC-133, TC-134, TC-135, TC-162 |
| FR-TRACKING-006 | TC-134, TC-162 |
| FR-TRACKING-007 | TC-139, TC-140, TC-141, TC-142, TC-144, TC-163 |
| FR-TRACKING-008 | TC-139, TC-140, TC-142, TC-148, TC-163 |
| FR-TRACKING-009 | TC-143, TC-144, TC-164 |
| FR-TRACKING-010 | TC-145, TC-146 |
| FR-TRACKING-011 | TC-147, TC-148, TC-149 |
| FR-TRACKING-012 | TC-136, TC-150 |
| FR-TRACKING-013 | TC-133, TC-137, TC-138, TC-151, TC-152, TC-153 |
| FR-TRACKING-014 | TC-133, TC-134, TC-162 |
| FR-TRACKING-015 | TC-151, TC-152, TC-153, TC-165 |
| FR-TRACKING-016 | TC-154, TC-155, TC-157 |
| FR-TRACKING-017 | TC-156, TC-157 |
| FR-TRACKING-018 | TC-158, TC-167 |
| FR-TRACKING-019 | TC-159, TC-160, TC-161 |
| FR-TRACKING-020 | TC-126, TC-130, TC-133, TC-139, TC-140, TC-143, TC-145, TC-147, TC-148, TC-151, TC-154, TC-156, TC-159, TC-173 |
| FR-TRACKING-021 | TC-172, TC-173 |
| FR-TRACKING-022 | TC-170 |
| FR-TRACKING-023 | TC-162, TC-163, TC-164, TC-165, TC-166, TC-167, TC-168, TC-171 |
| FR-TRACKING-024 | TC-130, TC-131, TC-132, TC-168 |

FR-TRACKING-020 items: 1 → TC-126; 2 → TC-133; 3 → TC-139, TC-140; 4 → TC-143; 5 → TC-145; 6 → TC-147, TC-148;
7 → TC-151; 8 → TC-154, TC-156; 9 → TC-159; 10 → TC-130, TC-131.

Flows: walk with network (UC-TRACKING-001) end to end by TC-162 and in the JVM by TC-133–TC-138; stop and resume
(UC-TRACKING-002) by TC-163, TC-164 and TC-139–TC-146; passive readings (UC-TRACKING-003) by TC-147–TC-150; without
network (UC-TRACKING-004) by TC-165 and TC-151–TC-153; always on and reboot (UC-TRACKING-005) by TC-166, TC-169 and
TC-126–TC-132; one-shot during tracking (UC-TRACKING-006) by TC-168 and TC-154–TC-157; verification (UC-TRACKING-007)
by TC-159–TC-161, TC-170–TC-173.
