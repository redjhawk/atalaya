# Test cases: issue #85, locator reduced tracking on low battery

Specification: `docs/specifications/locator-low-battery/functional.md` (FR-LOWBATT-001…023, new). It corrects, only
while reduced tracking lasts, FR-TRACKING-004 (interval), FR-TRACKING-024 (idle text) and FR-TRACKING-025 (no-movement
duration). Use cases: UC-LOWBATT-001…006 (new). Decision: ADR 0006 (no switch).

The #83, #100 and #84 catalogues hold up to TC-212. This change adds TC-213 onwards.

## Levels and boundaries

As in the #83 and #84 catalogues:

- **Integration (JVM)**: `apps/locator/app/src/test/`, run by `testDebugUnitTest`, without device, emulator or
  Robolectric. The location service core runs with the real tracker, offline queue, sender, device id store and
  `last.json` over a temporary files directory, a real OkHttp client and the local test server (`MockWebServer`, echo
  `200` unless said otherwise). Start events: **boot start**, **restart** (new process, no intent), **shell command**,
  **dismissal**, **fix command** (`REQUEST_LOCATION` from the command channel). Start event: boot start unless said
  otherwise.
- **Boundaries faked** (and only these): the **battery** (reports a level 0–100 and whether the device is charging,
  reports changes of either at a given virtual time, or is unreadable); activity recognition; the tracking location
  provider (records every active request opened and closed with its kind, interval, minimum interval between readings
  and minimum distance, and the passive listener; delivers readings); the one-shot location source; notification
  surface (records each notification shown or updated with its id, text and whether it sounds or vibrates);
  permissions; connectivity; log sink; clock and virtual time. Nothing sleeps: "at T0+X" means virtual time advanced
  to T0+X.
- **Unit (JVM)**: the pure mapping of the Play services tracking adapter (active request → Play services location
  request), called through its public function with the real Play services classes.
- **End-to-end (manual, on the device)**: `dumpsys battery`, `dumpsys location` and the panel on the reference device;
  the verify stage has no surface for them (`no-feature-path.md`).
- **Review**: README, manifest, status screen and test sources, checked by reading the files.

## Example values (all fake)

- `T0` = 1000000000000 ms; 1 min = 60000 ms, 10 min = 600000 ms, 15 min = 900000 ms, 30 min = 1800000 ms, 1 h =
  3600000 ms.
- `IDLE` = «Rastreo activo»; `LOW` = «Rastreo reducido: batería baja»; `BUSY` = «Obteniendo la ubicación».
- `Pk` = (`lat` 10.0 + 0.0005·k, `lon` 20.0), consecutive `Pk` about 55.6 m apart; `NEARk` = (`lat` 10.0 + 0.0001·k,
  `lon` 20.0), consecutive `NEARk` about 11 m apart and all within 50 m of `P0` for k ≤ 4. `Pk@a` is the active reading
  at `Pk` with `acc` a m (`acc` 25 when not given). Active readings have `prov` "fused" (with Google Play services) or
  "network" (without), passive ones "gps"; reading time equals delivery time.
- `HI`: the one-shot high-accuracy reading of #26 (`lat` 1.234567, `prov` "gps"), delivered 5000 ms after the
  one-shot asks. `PREV`: `last.json` before each case, as in #83.
- Battery: `B(n, unplugged)` = level n %, not charging; `B(n, charging)` = level n %, charging; `B(unreadable)` = the
  battery fake throws or returns no value. Every case starts at `B(80, unplugged)` unless its Given says otherwise.
- "With permissions", "with recognition" as in #83; Google Play services present unless said otherwise.

Request kinds as recorded by the fake tracking provider:

- **Moving request** = kind `balanced` (with Google Play services) or platform `network` (without), interval at most
  300000 ms, minimum distance 50 m (FR-TRACKING-004).
- **Reduced request** = kind `balanced` (with Google Play services) or platform `network` (without), interval
  900000 ms, minimum interval between readings 900000 ms, minimum distance 50 m, not waiting for an accurate location
  (FR-LOWBATT-008).
- **High request** = kind `high` (with Google Play services) or platform `gps` (without), as in #84.
- **Stop request** = the stop-point request of FR-TRACKING-007, kind `balanced` or platform `network`.

"Reduced moving" (R): with permissions and recognition, boot start at `B(80, unplugged)`; at T0+60000 the battery
reports `B(14, unplugged)`. Right after R exactly one active request is open and it is the reduced request; the
notification text is `LOW`.

"Going high" (G): as in #84: boot start, active `P0@40` at T0+60000, active `P1@150` at T0+120000; the only open
active request is the high request.

## Entering and leaving reduced tracking (integration, JVM)

| ID | FR | UC | Level | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|---|
| TC-213 | FR-LOWBATT-001, FR-LOWBATT-005, FR-LOWBATT-008, FR-LOWBATT-016, FR-LOWBATT-017 | UC-LOWBATT-001 steps 1–4 | Integration (JVM) | With permissions, with recognition; boot start at `B(80, unplugged)`; the moving request is open, text `IDLE`, active `P0` at T0+30000 stored | At T0+60000 the battery reports `B(14, unplugged)`; no location reading is delivered after that; virtual time to T0+120000 | At T0+120000 the moving request is closed and exactly one active request is open: the reduced request (kind `balanced`, interval 900000 ms, minimum interval 900000 ms, minimum distance 50 m, not waiting for an accurate location). The notification has text `LOW`, the same id as before, did not sound or vibrate, and exactly one notification is visible. At no moment are two active requests open | Change applied with no location reading; deadline 1 min; no second notification |
| TC-214 | FR-LOWBATT-008, FR-LOWBATT-009 | UC-LOWBATT-001 A5 | Integration (JVM) | With permissions, no Google Play services (recognition unavailable); boot start | At T0+60000 the battery reports `B(14, unplugged)`; active readings at `P0` with `acc` 150 and `P1` with `acc` 300 (`prov` "network") at T0+960000 and T0+1860000 | From T0+120000 on, exactly one active request is open: platform `network`, interval 900000 ms, minimum distance 50 m. No request of platform `gps` is opened during the run. The server fixes are `P0` (`acc` 150.0), `P1` (`acc` 300.0) | Fallback provider; bad accuracy never reaches `gps` |
| TC-215 | FR-LOWBATT-008 | UC-LOWBATT-001 step 3 | Unit (JVM) | The Play services tracking adapter's public mapping from an active request to the Play services location request | Map the reduced request | Priority `PRIORITY_BALANCED_POWER_ACCURACY` (102), interval 900000 ms, minimum update interval 900000 ms, minimum update distance 50.0 m, `waitForAccurateLocation` false | Builder defaults (min interval, wait for accurate) overridden |
| TC-216 | FR-LOWBATT-001, FR-LOWBATT-003 | UC-LOWBATT-001 A3, A4 | Integration (JVM) | With permissions, with recognition; boot start at `B(80, unplugged)` | In separate runs, at T0+60000 the battery reports: `B(15, unplugged)`; `B(14, charging)`; `B(0, charging)`; `B(14, unplugged)`; `B(0, unplugged)`. Virtual time to T0+180000 | With `B(15, unplugged)`, `B(14, charging)` and `B(0, charging)`: the only open active request is the moving request and the text is `IDLE`. With `B(14, unplugged)` and `B(0, unplugged)`: the only open active request is the reduced request and the text is `LOW` | Boundary 15 % exactly stays normal; low but charging; level 0 |
| TC-217 | FR-LOWBATT-001, FR-LOWBATT-002, FR-LOWBATT-003 | UC-LOWBATT-001 A2, UC-LOWBATT-002 A2 | Integration (JVM) | With permissions, with recognition; boot start at `B(80, unplugged)` | The battery reports, one every 10 min from T0+60000, all unplugged: 14, 13, 13, 17, 19, 20, 19, 17, 15, 14 | After each report, the open request and text are: 14 → reduced request, `LOW`; 13 → reduced, `LOW`; 13 again → reduced, `LOW`; 17 → reduced, `LOW`; 19 → reduced, `LOW`; 20 → moving request, `IDLE`; 19 → moving, `IDLE`; 17 → moving, `IDLE`; 15 → moving, `IDLE`; 14 → reduced, `LOW`. At no moment are two active requests open, and exactly one notification is visible throughout | Acceptance example 3; hysteresis both ways; repeated report of the same level; boundaries 19/20 |
| TC-218 | FR-LOWBATT-002, FR-LOWBATT-005, FR-LOWBATT-010, FR-LOWBATT-017 | UC-LOWBATT-002 steps 1–4, A4 | Integration (JVM) | R | At T0+120000 the battery reports `B(14, charging)`, no location reading follows; at T0+300000 the battery reports `B(14, unplugged)` | By T0+180000 the reduced request is closed and exactly one active request is open: the moving request (kind `balanced`, interval at most 300000 ms), not a high request; text `IDLE`, same notification id, no sound or vibration. By T0+360000 the moving request is closed and the reduced request is open; text `LOW` | Acceptance example 2; plug in at 14 %; unplug again at 14 % |
| TC-219 | FR-LOWBATT-002 | UC-LOWBATT-002 A1 | Integration (JVM) | R | In separate runs, at T0+120000 the battery reports: `B(20, unplugged)`; `B(100, charging)`; `B(19, charging)` | In every run, by T0+180000 the only open active request is the moving request and the text is `IDLE` | Exit at 20 % without charging; charging with full battery; charging inside the gap |
| TC-220 | FR-LOWBATT-004, FR-LOWBATT-006, FR-LOWBATT-016 | UC-LOWBATT-004 steps 1–4, A1, A2, A3, E1 | Integration (JVM) | With permissions, with recognition; service not running | In separate runs, start (boot start, restart and shell command each, the one-shot source never answering) with the battery at: `B(10, unplugged)`; `B(17, unplugged)`; `B(10, charging)`; `B(unreadable)`. Virtual time to T0+60000 | With `B(10, unplugged)`: the only open active request is the reduced request and the idle text is `LOW` (`BUSY` while the shell command's one-shot runs). With `B(17, unplugged)`, `B(10, charging)` and `B(unreadable)`: the only open active request is the moving request and the idle text is `IDLE`. No run opens a high request | Start in the gap starts normal; every start kind; unreadable battery |
| TC-221 | FR-LOWBATT-004 | UC-LOWBATT-004 A3 | Integration (JVM) | R, then the process dies | Restart in a new process with the battery at `B(17, unplugged)` | The only open active request is the moving request and the text is `IDLE` (the previous reduced mode is not remembered) | Restart in the gap after having been reduced |
| TC-222 | FR-LOWBATT-006 | UC-LOWBATT-002 E1, UC-LOWBATT-001 E2 | Integration (JVM) | R | At T0+120000 the battery becomes `B(unreadable)` | By T0+180000 the only open active request is the moving request and the text is `IDLE`; the service is still running | Battery stops being readable mid-run |

## Reduced tracking while moving (integration, JVM)

| ID | FR | UC | Level | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|---|
| TC-223 | FR-LOWBATT-009 | UC-LOWBATT-001 A1 | Integration (JVM) | R | Active `P0@150` at T0+960000, `P1@200` at T0+1860000, `P2@101` at T0+2760000 | After every reading the only open active request is the reduced request; no high request is opened during the run. The server fixes are `P0` (`acc` 150.0), `P1` (`acc` 200.0), `P2` (`acc` 101.0) | Hybrid accuracy not applied in reduced tracking |
| TC-224 | FR-LOWBATT-010 | UC-LOWBATT-001 step 3, UC-LOWBATT-002 step 6 | Integration (JVM) | G | At T0+180000 the battery reports `B(14, unplugged)`; at T0+1200000 it reports `B(14, charging)`; active `P2@150` at T0+1260000 | By T0+240000 the high request is closed and exactly one active request is open: the reduced request. By T0+1260000 (before `P2`) the reduced request is closed and the only open request is the moving request (kind `balanced`), not the high request. Right after `P2@150` the only open request is the high request. At no moment are two active requests open | High → reduced; back to normal starts balanced; hybrid accuracy applies again |
| TC-225 | FR-LOWBATT-011, FR-LOWBATT-012 | UC-LOWBATT-001 steps 6–8 | Integration (JVM) | R | Active `P0`…`P4` at T0+60000, T0+960000, T0+1860000, T0+2760000, T0+3660000 (one hour of moving, one every 15 min) | The server fixes are `P0`…`P4` in this order (5 fixes, at least 4 in the hour), each with its `ts` equal to its reading time, and the test server received each one by its reading time + 900000 ms; at the end the queue count is 0 | Acceptance example 1; 15-min delivery deadline |
| TC-226 | FR-LOWBATT-012 | UC-LOWBATT-001 A6 | Integration (JVM) | R; no network from T0+60000 | Active `P0` at T0+960000 and `P1` at T0+1860000; network returns at T0+2000000 | Before T0+2000000 the test server received no fix. After network returns the server fixes are `P0`, `P1`, each once (no duplicates); the queue count is 0 | Offline in reduced tracking |
| TC-227 | FR-LOWBATT-008 | UC-LOWBATT-001 A9 | Integration (JVM) | R; `P0` stored at T0+60000 | Passive `P1` at T0+120000; passive reading at (`lat` 10.0006, `lon` 20.0), about 11 m from `P1`, at T0+130000 | The server fixes are `P0`, `P1`; the only open active request is still the reduced request | Passive readings unchanged in reduced tracking; under 50 m not stored |

## Still and no movement (integration, JVM)

| ID | FR | UC | Level | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|---|
| TC-228 | FR-LOWBATT-013, FR-LOWBATT-016 | UC-LOWBATT-003 steps 1–6 | Integration (JVM) | With permissions, with recognition; boot start; `STILL` at T0+60000, stop reading `P0` at T0+61000; 0 active requests | At T0+120000 the battery reports `B(14, unplugged)`; virtual time to T0+3720000; at T0+3720000 recognition reports `WALKING` | From T0+120000 to T0+3720000 there are 0 active requests (the passive listener stays registered) and by T0+180000 the text is `LOW`. Right after `WALKING` exactly one active request is open: the reduced request | Acceptance example 4; mode change while still opens nothing; resume opens the mode's request |
| TC-229 | FR-LOWBATT-013, FR-LOWBATT-002 | UC-LOWBATT-003 A1 | Integration (JVM) | As TC-228 up to T0+180000 (still, reduced, `LOW`) | At T0+240000 the battery reports `B(14, charging)`; at T0+600000 recognition reports `WALKING` | From T0+240000 to T0+599999 there are 0 active requests and by T0+300000 the text is `IDLE`. Right after `WALKING` exactly one active request is open: the moving request | Back to normal while still opens nothing |
| TC-230 | FR-LOWBATT-013 | UC-LOWBATT-003 step 5 | Integration (JVM) | As TC-228 up to T0+180000; `P0` is the last stored point | Passive `NEAR2` at T0+240000; passive `P1` at T0+300000 | After `NEAR2` there are still 0 active requests; right after `P1` exactly one active request is open: the reduced request. The server fixes are `P0`, `P1` | Resume by passive reading in reduced tracking |
| TC-231 | FR-LOWBATT-014 | UC-LOWBATT-003 steps 8–10, E1 | Integration (JVM) | R; `P0` stored at T0+960000 | Run 1: `STILL` at T0+1000000, the open request receives `P1` at T0+1001000. Run 2: `STILL` at T0+1000000, the stop request never answers | On `STILL` the reduced request is closed and exactly one active request is open: the stop request (kind `balanced`), not high. Run 1: after `P1` there are 0 active requests and the server fixes are `P0`, `P1`. Run 2: at T0+1029999 the stop request is still open; at T0+1030000 there are 0 active requests and the server fixes are `P0` only | Stop point balanced in reduced tracking; 30 s limit |
| TC-232 | FR-LOWBATT-015 | UC-LOWBATT-003 step 7, A2 | Integration (JVM) | R (count starts at T0+60000) | Run 1: active `P0`, `P1`, `P2`, `P3` at T0+960000, T0+1860000, T0+2760000, T0+3660000. Run 2: active `NEAR0` at T0+960000 (stored as first point), then `NEAR1` at T0+1860000 (11 m from `NEAR0`, not stored); no more readings | Run 1: at T0+3660000 the only open request is the reduced request (still moving). Run 2: at T0+2759999 the reduced request is still open; at T0+2760000 (30 min after the last stored point) the reduced request is closed and the stop request is open; it is not closed before T0+2760000 | 30 min instead of 10 min; boundary just before 30 min |
| TC-233 | FR-LOWBATT-015 | UC-LOWBATT-001 step 5, UC-LOWBATT-002 step 5 | Integration (JVM) | With permissions, with recognition; boot start; active `P0` at T0+60000 stored | Run 1: at T0+540000 the battery reports `B(14, unplugged)`; no more readings. Run 2: R, active `P0` at T0+960000, at T0+2400000 the battery reports `B(14, charging)`; no more readings | Run 1: at T0+660000 (10 min after `P0`) the reduced request is still open; at T0+2339999 it is still open; at T0+2340000 (30 min after the switch) the stop request is open. Run 2: at T0+2400000 the moving request is open; at T0+2999999 it is still open; at T0+3000000 (10 min after the switch) the stop request is open | Count restarts on a mode change, both ways |
| TC-234 | FR-LOWBATT-015 | UC-LOWBATT-003 A3 | Integration (JVM) | With permissions, recognition unavailable (no `ACTIVITY_RECOGNITION` permission); boot start | At T0+60000 the battery reports `B(14, unplugged)`; no readings; virtual time to T0+7260000 | From T0+120000 to T0+7260000 exactly one active request is open: the reduced request; no stop request is opened | No recognition: never still |

## Notification and one-shot (integration, JVM)

| ID | FR | UC | Level | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|---|
| TC-235 | FR-LOWBATT-016, FR-LOWBATT-018 | UC-LOWBATT-005 steps 1–5 | Integration (JVM) | R | Fix command at T0+120000; `HI` 5000 ms later | Text sequence of the one notification id: `LOW` → `BUSY` (at T0+120000) → `LOW` (at T0+125000). The one-shot source counted exactly one high-accuracy request; the server received `HI` (`prov` "gps"); `last.json` holds `HI`. Before, during and after the one-shot the only open tracking request is the reduced request, and no tracking high request was opened | Acceptance example 5; one-shot uses high accuracy in reduced mode |
| TC-236 | FR-LOWBATT-018, FR-LOWBATT-013 | UC-LOWBATT-005 A1, E1 | Integration (JVM) | As TC-228 up to T0+180000 (still, reduced) | Run 1: shell command at T0+240000, `HI` 5000 ms later. Run 2: shell command at T0+240000, the one-shot source never answers (high accuracy, last known and network all fail) | Run 1: the server received `HI` and the text returns to `LOW` at T0+245000. Run 2: after the one-shot time limit the server received the no-location report of `FR-ONESHOT` and the text returns to `LOW`. In both runs there are 0 tracking active requests before and after the one-shot | One-shot while still in reduced tracking; one-shot failure |
| TC-237 | FR-LOWBATT-016, FR-LOWBATT-018 | UC-LOWBATT-005 A2 | Integration (JVM) | R | Fix command at T0+120000; the battery reports `B(14, charging)` at T0+122000; `HI` at T0+125000 | The text is `BUSY` from T0+120000 until T0+125000 and `IDLE` after; the server received `HI`; after T0+125000 the only open tracking request is the moving request | Battery change during a one-shot |
| TC-238 | FR-LOWBATT-017 | UC-LOWBATT-003 step 4 | Integration (JVM) | R | Dismissal three times in a row | After each one the notification is visible again with text `LOW`, same id, no sound or vibration | Dismissal in reduced tracking |

## No switch, logs and permissions

| ID | FR | UC | Level | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|---|
| TC-239 | FR-LOWBATT-007 | UC-LOWBATT-001 E1 | Integration (JVM) | Run 1: boot start at `B(80, unplugged)`. Run 2: R | Deliver, one every 2 min, every start event (shell command, other start, dismissal), the fix command, and a command-channel message of an unknown type `SET_TRACKING_MODE` with payload `{"mode":"reduced"}` (run 1) or `{"mode":"normal"}` (run 2); each one-shot answered by `HI` 5000 ms later | Run 1: after each event (once any one-shot ends) the only open tracking request is the moving request and the text is `IDLE`. Run 2: the reduced request and `LOW` | No command, intent or server message forces the mode |
| TC-240 | FR-LOWBATT-007 | UC-LOWBATT-001 E1 | Review | `AndroidManifest.xml`, the service's accepted intent actions, the notification builder and the status screen | Read them | No intent action, extra, setting, notification action or status-screen control names or changes the tracking mode; the mode is read only from the battery | No switch (ADR 0006) |
| TC-241 | FR-LOWBATT-019 | UC-LOWBATT-001 step 10, UC-LOWBATT-002 step 7 | Integration (JVM) | The run of TC-225 with readings moved to `Lk` = (`lat` 10.123 + 0.0005·k, `lon` 20.456), then the battery reports `B(14, charging)` and `B(14, unplugged)`; the log sink captured | Read every captured log line | No line contains `10.12` nor `20.45` | Logs on mode changes both ways |
| TC-242 | FR-LOWBATT-020 (item 11), FR-TRACKING-019 | UC-LOWBATT-006 postconditions | Integration (JVM) | The existing manifest test (TC-159, TC-160) | Run it against the merged manifest | It passes with the same ten allowed permissions; no new permission is declared for reading the battery | No new permission |

## Verification and documentation

| ID | FR | UC | Level | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|---|
| TC-243 | FR-LOWBATT-020 | UC-LOWBATT-006 step 2, E1, E2 | Integration (JVM) | No device or emulator attached | Run `apps/locator/gradlew -p apps/locator --offline assembleDebug lintDebug testDebugUnitTest` | The build succeeds and the test report lists TC-213…TC-239, TC-241 and TC-242 as passed: item 1 → TC-213, TC-215; 2 → TC-218; 3 → TC-217; 4 → TC-220; 5 → TC-223, TC-224; 6 → TC-225; 7 → TC-228, TC-229, TC-231; 8 → TC-232; 9 → TC-235; 10 → TC-213; 11 → TC-242. Each test takes under 5 s of real time (the 15 min, 30 min and 1 h waits are virtual) | No real time; no device |
| TC-244 | FR-LOWBATT-021 | UC-LOWBATT-006 step 3 | Review | The test sources added by this change and the README examples | Read them | Every coordinate is a fake value of the form `Pk`, `NEARk` or `Lk` above; none is a real place of the owner | Fake data only |
| TC-245 | FR-LOWBATT-022 | UC-LOWBATT-006 step 1 | Review | `apps/locator/README.md` | Read it | It describes: entry below 15 % and not charging; exit when charging or at 20 % or more; moving request balanced every 15 min, never high accuracy nor GPS; no-movement after 30 min; no request while still; the text «Rastreo reducido: batería baja»; «Actualizar ahora» unchanged. No sentence says the idle notification always says «Rastreo activo» without the reduced-tracking exception | Old "always «Rastreo activo»" wording amended (TC-170 of #83) |
| TC-246 | FR-LOWBATT-023 | UC-LOWBATT-006 step 4 | Review | `apps/locator/README.md` | Read the manual checklist | It has the four steps of TC-247…TC-250 | Checklist present |

## End-to-end on the device (manual checklist)

Reference device (Android 14) with root and Google Play services, `ACTIVITY_RECOGNITION` granted by the agent (#82),
service running. Every case ends with `su -c dumpsys battery reset`.

| ID | FR | UC | Level | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|---|
| TC-247 | FR-LOWBATT-023, FR-LOWBATT-001, FR-LOWBATT-002, FR-LOWBATT-005, FR-LOWBATT-016 | UC-LOWBATT-006 step 4.1 | End-to-end | Notification shows «Rastreo activo» | `su -c dumpsys battery set level 10` and `su -c dumpsys battery unplug`; wait 1 min; then `su -c dumpsys battery reset` | Within 1 min the notification reads «Rastreo reducido: batería baja»; within 1 min of the reset it reads «Rastreo activo» again; there is one notification throughout | Feature path of the issue |
| TC-248 | FR-LOWBATT-023, FR-LOWBATT-003 | UC-LOWBATT-006 step 4.2 | End-to-end | Notification shows «Rastreo activo» | `set level 14`, `unplug`; then `set level 17`; then `set level 20` | After 14: «Rastreo reducido: batería baja»; after 17: still «Rastreo reducido: batería baja»; after 20: «Rastreo activo» | Hysteresis on the device |
| TC-249 | FR-LOWBATT-023, FR-LOWBATT-008, FR-LOWBATT-009 | UC-LOWBATT-006 step 4.3 | End-to-end | Reduced tracking (as TC-247 before the reset), walking or in a car | Run `su -c dumpsys location` | One request of `com.jorge.locator` is listed with balanced accuracy and an interval of 15 min; none of provider `gps` nor of high accuracy | No GPS in reduced tracking |
| TC-250 | FR-LOWBATT-023, FR-LOWBATT-018 | UC-LOWBATT-006 step 4.4, UC-LOWBATT-005 | End-to-end | Reduced tracking (as TC-247 before the reset) | Press «Actualizar ahora» in the panel map | A new fix appears in the panel; the notification shows «Obteniendo la ubicación» and then «Rastreo reducido: batería baja» again | «Actualizar ahora» unchanged |

## Existing cases

- Every existing locator JVM case (#25…#84) runs at the default `B(80, unplugged)`, so it stays in normal tracking and
  its expected `IDLE` text, request kinds and 10-min no-movement timeout are unchanged.
- TC-159 and TC-160 (#83, manifest) are unchanged and are reused by TC-242.
- TC-170 (#83, README) now also needs the reduced-tracking exception of TC-245.

## Coverage

| FR | Cases |
|---|---|
| FR-LOWBATT-001 | TC-213, TC-216, TC-217, TC-247 |
| FR-LOWBATT-002 | TC-217, TC-218, TC-219, TC-229, TC-247 |
| FR-LOWBATT-003 | TC-216, TC-217, TC-248 |
| FR-LOWBATT-004 | TC-220, TC-221 |
| FR-LOWBATT-005 | TC-213, TC-218, TC-247 |
| FR-LOWBATT-006 | TC-220, TC-222 |
| FR-LOWBATT-007 | TC-239, TC-240 |
| FR-LOWBATT-008 | TC-213, TC-214, TC-215, TC-227, TC-249 |
| FR-LOWBATT-009 | TC-214, TC-223, TC-249 |
| FR-LOWBATT-010 | TC-218, TC-224 |
| FR-LOWBATT-011 | TC-225 |
| FR-LOWBATT-012 | TC-225, TC-226 |
| FR-LOWBATT-013 | TC-228, TC-229, TC-230, TC-236 |
| FR-LOWBATT-014 | TC-231 |
| FR-LOWBATT-015 | TC-232, TC-233, TC-234 |
| FR-LOWBATT-016 | TC-213, TC-220, TC-228, TC-235, TC-237, TC-247 |
| FR-LOWBATT-017 | TC-213, TC-218, TC-238 |
| FR-LOWBATT-018 | TC-235, TC-236, TC-237, TC-250 |
| FR-LOWBATT-019 | TC-241 |
| FR-LOWBATT-020 | TC-243, TC-242 |
| FR-LOWBATT-021 | TC-244 |
| FR-LOWBATT-022 | TC-245 |
| FR-LOWBATT-023 | TC-246, TC-247, TC-248, TC-249, TC-250 |

Flows: "Batería baja en movimiento" by TC-213 and TC-225 (end to end TC-247, TC-249); "Enchufar" by TC-218;
"Recuperar batería sin cargar" by TC-217 and TC-219 (end to end TC-248); "Batería baja quieto" by TC-228; "Actualizar
ahora en rastreo reducido" by TC-235 (end to end TC-250).
