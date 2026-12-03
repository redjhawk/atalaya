# Test cases: issue #84, locator hybrid accuracy

Specification: `docs/specifications/locator-hybrid-accuracy/functional.md` (FR-HYBRID-001…013, new). It also changes
FR-TRACKING-004, FR-TRACKING-027, item 14 of FR-TRACKING-020 and acceptance criterion 12 of
`docs/specifications/locator-tracking/functional.md`. Use cases: UC-HYBRID-001…004 (new).

The #83 and #100 catalogues hold TC-126…TC-187. This change adds TC-188 onwards.

## Levels and boundaries

As in the #83 and #100 catalogues:

- **Integration (JVM)**: the location service core with the real tracker, offline queue, sender, device id store and
  `last.json` over a temporary files directory, a real OkHttp client and the local test server (`MockWebServer`,
  echo `200`). Start event: **boot start** unless said otherwise.
- **Boundaries faked** (and only these): activity recognition (reports an activity, or is unavailable); the tracking
  location provider (records every active request opened and closed with its kind, interval and minimum distance, and
  the passive listener; delivers readings to the open active request and to the passive listener); the one-shot
  source; notification surface; permissions; connectivity; log sink; clock and virtual time. Nothing sleeps: "at
  T0+X" means virtual time advanced to T0+X.
- **Unit (JVM)**: the pure mapping of the Play services tracking adapter (active request → Play services location
  request), called through its public function with the real Play services classes.
- **End-to-end (manual, on the device)**: `dumpsys location` on the reference device; the verify stage has no surface
  for it (`no-feature-path.md`).
- **Review**: README and test sources, checked by reading the files.

## Example values (all fake)

Those of the #83 catalogue: `T0` = 1000000000000 ms; 1 min = 60000 ms, 10 min = 600000 ms; `Pk` = (`lat`
10.0 + 0.0005·k, `lon` 20.0), consecutive `Pk` about 55.6 m apart, so every `Pk` is stored by distance. Active readings have `prov` "fused" (with Google Play services) or
"network" (without), passive ones "gps"; reading time equals delivery time. `Pk@a` is the active reading at `Pk` with
`acc` a m. "With permissions" and "with recognition" as in #83; Google Play services present unless said otherwise.

Request kinds as recorded by the fake tracking provider:

- **Moving request** = kind `balanced` (with Google Play services) or platform `network` (without), interval at most
  300000 ms, minimum distance 50 m.
- **High request** = kind `high` (with Google Play services) or platform `gps` (without), with the same interval and
  minimum distance as the moving request.
- **Stop request** = the stop-point request of FR-TRACKING-007, kind `balanced` or platform `network`.

"Going high" (G): boot start with permissions and recognition, active `P0@40` at T0+60000, active `P1@150` at
T0+120000. Right after G exactly one active request is open and it is the high request.

## Going to high accuracy (integration, JVM)

| ID | FR | UC | Level | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|---|
| TC-188 | FR-HYBRID-001 | UC-HYBRID-001 preconditions | Integration (JVM) | With permissions, with recognition | In separate runs: boot start with Google Play services; boot start without Google Play services; restart in a new process | Right after start exactly one active request is open: the moving request (`balanced` with Play services, `network` without); no request of kind `high` or `gps` has been opened | Every start path begins balanced |
| TC-189 | FR-HYBRID-002, FR-HYBRID-004, FR-HYBRID-005, FR-HYBRID-007 | UC-HYBRID-001 steps 1–5, 7, 9 | Integration (JVM) | With permissions, with recognition; boot start | Active `P0@40` at T0+60000; active `P1@150` at T0+120000; active `P2@8` at T0+240000 | Right after `P0@40` the only open active request is the moving request. Right after `P1@150` the moving request is closed and exactly one active request is open: kind `high`, the same interval as the moving request and minimum distance 50 m. The server fixes are `P0` (`acc` 40.0), `P1` (`acc` 150.0), `P2` (`acc` 8.0) in this order. The notification text is «Rastreo activo» before and after the change | Acceptance example 1; the bad reading itself is stored and sent |
| TC-190 | FR-HYBRID-002 | UC-HYBRID-001 A1 | Integration (JVM) | With permissions, with recognition; boot start | In separate runs, active `P0` at T0+60000 with `acc`: 100.0; 80.0; 100.5 | With `acc` 100.0 and 80.0 the only open active request is still the moving request (none of kind `high` was opened); with `acc` 100.5 it is the high request. In all three runs the server fixes are `P0` only | Boundary 100 m exactly; between 50 and 100 m; just over 100 m |
| TC-191 | FR-HYBRID-002, FR-HYBRID-005, FR-TRACKING-012 | UC-HYBRID-001 E1, UC-HYBRID-002 E1 | Integration (JVM) | With permissions, with recognition; boot start | Active reading at `P0` with `acc` 150 but `prov` "bogus" at T0+60000; then active `P1@40` and `P2@150` (going high); then active readings at `P3`, `P4`, `P5` with `acc` 10 and `prov` "bogus" | After the "bogus" `P0` the only open request is the moving request. After `P2@150` it is the high request and it stays the high request after the three "bogus" readings. The server fixes are `P1`, `P2` | Invalid reading neither raises nor counts toward lowering |

## Going back to balanced accuracy (integration, JVM)

| ID | FR | UC | Level | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|---|
| TC-192 | FR-HYBRID-003, FR-HYBRID-005, FR-HYBRID-007 | UC-HYBRID-002 steps 1–4 | Integration (JVM) | G | Active `P2@10` at T0+240000, `P3@12` at T0+360000, `P4@9` at T0+480000 | After `P2@10` and after `P3@12` the only open active request is the high request. Right after `P4@9` the high request is closed and exactly one active request is open: the moving request (`balanced`, same interval, 50 m). The server fixes are `P0`, `P1`, `P2`, `P3`, `P4` | Acceptance example 2; two good readings are not enough |
| TC-193 | FR-HYBRID-003 | UC-HYBRID-002 A1 | Integration (JVM) | G | Active `P2@10`, `P3@80`, `P4@12`, `P5@9`, `P6@11`, one every 2 min from T0+240000 | Right after `P5@9` the only open active request is still the high request; right after `P6@11` it is the moving request. The server fixes are `P0`…`P6` | A reading over 50 m resets the count |
| TC-194 | FR-HYBRID-003 | UC-HYBRID-002 A3 | Integration (JVM) | G | Active `P2@50`, `P3@50`, `P4@50` | Right after `P4@50` the only open active request is the moving request | Boundary 50 m exactly counts as good |
| TC-195 | FR-HYBRID-002, FR-HYBRID-003 | UC-HYBRID-002 step 6 | Integration (JVM) | With permissions, with recognition; boot start | Active `P0@10`, `P1@12` (balanced, both good), `P2@150`, `P3@9`, `P4@11`, `P5@8`, `P6@200`, one every 2 min | After `P3@9` and after `P4@11` the open request is the high request (good readings before going high do not count); after `P5@8` it is the moving request; after `P6@200` it is the high request again. Exactly 2 high requests were opened in the run | Count starts at zero on going high; repeated switching |

## Going still in high accuracy (integration, JVM)

| ID | FR | UC | Level | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|---|
| TC-196 | FR-HYBRID-006, FR-HYBRID-007, FR-HYBRID-001 | UC-HYBRID-003 steps 1–6 | Integration (JVM) | G | Report `STILL` at T0+180000; the open request receives active `P2@20` at T0+181000; virtual time to T0+900000; report `WALKING` at T0+900000 | Right after `STILL` the high request is closed and exactly one active request is open: kind `balanced` (the stop request), not `high`. After `P2@20` there are 0 active requests, and still 0 at T0+899999. Right after `WALKING` exactly one active request is open: the moving request, kind `balanced`. The server fixes are `P0`, `P1`, `P2` | Acceptance examples 3 and 4; restart from high does not keep high |
| TC-197 | FR-HYBRID-006, FR-HYBRID-001 | UC-HYBRID-003 A1 | Integration (JVM) | G (the no-movement count restarts at `P1`, T0+120000) | Virtual time to T0+720000; the stop request receives `P2@30` at T0+721000; passive `P3` (`acc` 20) at T0+1000000 | At T0+719999 the only open request is the high request. At T0+720000 the high request is closed and the open request is the stop request (`balanced`). From T0+721000 until the passive `P3` there are 0 active requests. Right after the passive `P3` exactly one active request is open: the moving request (`balanced`). The server fixes are `P0`, `P1`, `P2`, `P3` | Still by no-movement timeout; resume by passive reading starts balanced |
| TC-198 | FR-HYBRID-006 | UC-HYBRID-003 E1, step 4 | Integration (JVM) | G | Report `STILL` at T0+180000; the stop request never answers; virtual time to T0+3780000 | From T0+210000 to T0+3780000 there are 0 active requests; no request of kind `high` is opened after T0+180000 | No stop point; still for 1 h after |
| TC-199 | FR-HYBRID-006, FR-HYBRID-008 | UC-HYBRID-003 step 3 | Integration (JVM) | G | Report `STILL` at T0+180000; the stop request receives `P2` with `acc` 300 at T0+181000; virtual time to T0+900000 | `P2` reaches the server (`acc` 300.0); from T0+181000 to T0+900000 there are 0 active requests; no request of kind `high` was opened after T0+180000 | The stop-point reading is not a moving-request reading: bad accuracy there does not go high |
| TC-200 | FR-HYBRID-001, FR-HYBRID-007 | UC-HYBRID-003 step 5 | Integration (JVM) | G | Report `STILL` at T0+180000; report `WALKING` at T0+185000, before the stop request answers | Right after `WALKING` the stop request is closed and exactly one active request is open: the moving request (`balanced`) | Resume while stopping starts balanced, not high |

## Passive readings and other edges (integration, JVM)

| ID | FR | UC | Level | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|---|
| TC-201 | FR-HYBRID-002, FR-HYBRID-003, FR-HYBRID-005 | UC-HYBRID-001 A2, UC-HYBRID-002 A2 | Integration (JVM) | With permissions, with recognition; boot start; active `P0@40` at T0+60000 | Passive `P1` with `acc` 400 at T0+120000. Then active `P2@150` at T0+180000; passive `P3`, `P4`, `P5` with `acc` 5 at T0+200000, T0+220000, T0+240000 | After the passive `P1` the only open active request is the moving request. After `P2@150` it is the high request, and after the three good passive readings it is still the high request. The server fixes are `P0`, `P1`, `P2`, `P3`, `P4`, `P5` | Passive readings are stored but neither raise nor lower |
| TC-202 | FR-HYBRID-002, FR-HYBRID-003, FR-HYBRID-004 | UC-HYBRID-001 A3, UC-HYBRID-002 A4, UC-HYBRID-003 A2 | Integration (JVM) | With permissions, recognition unavailable (no Google Play services) | Boot start; active `P0` (`prov` "network", `acc` 150) at T0+60000; virtual time to T0+3660000 with no readings; then active `P1@10`, `P2@12`, `P3@9` (`prov` "gps") every 2 min | Right after `P0` the open request is of platform `gps` with the same interval and minimum distance (50 m) as the `network` request; at T0+3660000 it is still that single `gps` request; right after `P3@9` exactly one active request is open, of platform `network` | Without Play services; without recognition it never goes still, only good readings end high |
| TC-203 | FR-HYBRID-008 | UC-HYBRID-001 E2 | Integration (JVM) | G | No more readings; virtual time to T0+719999 | Exactly one active request is open throughout and it is the high request | High accuracy gives no readings |
| TC-204 | FR-HYBRID-007, FR-HYBRID-008, FR-HYBRID-006 | UC-HYBRID-001 step 4, UC-HYBRID-002 step 4, UC-HYBRID-003 step 4 | Integration (JVM) | The runs of TC-189, TC-192, TC-193, TC-195, TC-196, TC-197, TC-199 and TC-202 | Read the open/close record of the fake tracking provider | At no moment are two active requests open at once. Every high (or `gps`) request was opened right after an active moving-request reading with `acc` over 100 m while moving, and no high request is open at any moment the device is still | Invariants across every switch |

## Request mapping and logs (unit and integration, JVM)

| ID | FR | UC | Level | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|---|
| TC-205 | FR-HYBRID-004, FR-TRACKING-027 | UC-HYBRID-001 step 5 | Unit (JVM) | The Play services tracking adapter's public mapping from an active request to the Play services location request | Map the high request (`high`, 120000 ms, 50 m) and the moving request (`balanced`, 120000 ms, 50 m) | The high one has priority `PRIORITY_HIGH_ACCURACY` (100), interval 120000 ms, minimum update distance 50.0 m and `waitForAccurateLocation` false. The balanced one keeps priority `PRIORITY_BALANCED_POWER_ACCURACY` (102) and `waitForAccurateLocation` false | Builder default for high overridden; balanced unchanged |
| TC-206 | FR-HYBRID-009, FR-TRACKING-018 | UC-HYBRID-001 step 8, UC-HYBRID-004 step 5 | Integration (JVM) | The readings of TC-195 (same `acc` sequence and times) moved to `Lk` = (`lat` 10.123 + 0.0005·k, `lon` 20.456), with the log sink captured | Read every captured log line | No line contains `10.12` nor `20.45` (no latitude or longitude of a reading) | Logs on every switch up and down |

## Verification and documentation

| ID | FR | UC | Level | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|---|
| TC-207 | FR-HYBRID-010 | UC-HYBRID-004 step 2, E1, E2 | Integration (JVM) | No device or emulator attached | Run `apps/locator/gradlew -p apps/locator --offline assembleDebug lintDebug testDebugUnitTest` | The build succeeds and the test report lists TC-188…TC-206 as passed: item 1 → TC-188, TC-196; 2 → TC-189, TC-190; 3 → TC-192, TC-193; 4 → TC-189, TC-205; 5 → TC-189; 6 → TC-196, TC-197; 7 → TC-201; 8 → TC-204. Each test takes under 5 s of real time (the 30 s, 10 min and 1 h waits are virtual) | No real time; no device |
| TC-208 | FR-HYBRID-011 | UC-HYBRID-004 step 3 | Review | The test sources added by this change and the README examples | Read them | Every coordinate is a fake value of the form `Pk` above (around `lat` 10.0, `lon` 20.0); none is a real place of the owner | Fake data only |
| TC-209 | FR-HYBRID-012 | UC-HYBRID-004 step 1 | Review | `apps/locator/README.md` | Read it | It describes: balanced accuracy by default; going to high accuracy while moving after a reading with `acc` > 100 m; back to balanced after 3 readings in a row with `acc` ≤ 50 m or on going still; never a high-accuracy request while still. No sentence says the tracking never uses high accuracy or GPS | Old "never GPS" wording removed |
| TC-210 | FR-HYBRID-013 | UC-HYBRID-004 step 4 | Review | `apps/locator/README.md` | Read the manual checklist | It has the two steps of TC-211 and TC-212 | Checklist present |

## End-to-end on the device (manual checklist)

Reference device (Android 14) with root and Google Play services, `ACTIVITY_RECOGNITION` granted by the agent (#82).

| ID | FR | UC | Level | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|---|
| TC-211 | FR-HYBRID-013, FR-HYBRID-002, FR-HYBRID-008, FR-TRACKING-027 | UC-HYBRID-001, UC-HYBRID-004 step 4.1 | End-to-end | Tracking active, in a car on a road without Wi-Fi nearby | When the status screen or panel shows a point with `acc` over 100 m, run `su -c dumpsys location` | A high-accuracy (or `gps`) request of `com.jorge.locator` is listed; in the panel map the day trail after that point does not jump hundreds of metres | Cells only |
| TC-212 | FR-HYBRID-013, FR-HYBRID-006 | UC-HYBRID-003, UC-HYBRID-004 step 4.2 | End-to-end | State of TC-211, high-accuracy request listed | Park and leave the device still; after the stop point appears, run `su -c dumpsys location` | No active request of `com.jorge.locator` is listed (a passive one may appear), neither high accuracy nor other | Stop while high |

## Existing cases

- TC-184 and TC-185 (#100) stay valid: their runs deliver only readings with `acc` 25, so no request goes high; item 14
  of FR-TRACKING-020 ("no high accuracy outside hybrid accuracy") is now proved by them together with TC-204 and
  TC-205.
- TC-186 (#100) stays valid: the device is still throughout, so no `gps` or high-accuracy request may appear
  (FR-TRACKING-027 as changed, acceptance criterion 12).

## Coverage

| FR | Cases |
|---|---|
| FR-HYBRID-001 | TC-188, TC-196, TC-197, TC-200 |
| FR-HYBRID-002 | TC-189, TC-190, TC-191, TC-195, TC-201, TC-202, TC-211 |
| FR-HYBRID-003 | TC-192, TC-193, TC-194, TC-195, TC-201, TC-202 |
| FR-HYBRID-004 | TC-189, TC-202, TC-205 |
| FR-HYBRID-005 | TC-189, TC-191, TC-192, TC-201 |
| FR-HYBRID-006 | TC-196, TC-197, TC-198, TC-199, TC-204, TC-212 |
| FR-HYBRID-007 | TC-189, TC-192, TC-196, TC-200, TC-204 |
| FR-HYBRID-008 | TC-199, TC-203, TC-204, TC-211 |
| FR-HYBRID-009 | TC-206 |
| FR-HYBRID-010 | TC-207 |
| FR-HYBRID-011 | TC-208 |
| FR-HYBRID-012 | TC-209 |
| FR-HYBRID-013 | TC-210, TC-211, TC-212 |
| FR-TRACKING-004, FR-TRACKING-027, FR-TRACKING-020 item 14 (changed) | TC-188, TC-205, TC-204, TC-184, TC-185, TC-186 |

Flows: "Carretera sin Wi-Fi" end to end by TC-211 and in the JVM by TC-189; "Vuelta a zona con Wi-Fi" by TC-192;
"Parada" by TC-212 and TC-196–TC-199; "Ciudad con Wi-Fi" by TC-190 and TC-195 (good readings stay balanced).
