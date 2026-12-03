# Test cases: issue #100, locator tracking stops without a first `STILL`

Specification: `docs/specifications/locator-tracking/functional.md`. This change adds FR-TRACKING-025 (going still by
no-movement timeout), FR-TRACKING-026 (a passive reading at 50 m or more resumes moving) and FR-TRACKING-027 (no
tracking request waits for an accurate location), and changes FR-TRACKING-009 (resuming also from "leaves `STILL`" and
from still by no-movement timeout). Use cases: UC-TRACKING-008 (new), UC-TRACKING-001, -002, -003 and -007 (changed).

The #83 catalogue (`docs/changes/2026-12-02-2220-issue-83-79-locator-rastreo-continuo-por-movimie/testcases.md`)
holds TC-126…TC-173. This change redefines some of them (section "Existing cases changed") and adds TC-174 onwards.

## Levels and boundaries

As in the #83 catalogue:

- **Integration (JVM)**: the location service core with the real offline queue, sender, device id store and
  `last.json` over a temporary files directory, a real OkHttp client and the local test server (`MockWebServer`,
  echo `200`). Start events: **boot start**, **restart** (new process, no intent), **shell command**.
- **Boundaries faked** (and only these): activity recognition (reports an activity, or is unavailable); the tracking
  location provider (records every active request opened and closed with kind, interval and minimum distance, and the
  passive listener; delivers active and passive readings); the one-shot source; notification surface; permissions;
  connectivity; clock and virtual time. Nothing sleeps: "at T0+X" means virtual time advanced to T0+X.
- **Unit (JVM)**: pure mappings of the Play services adapters (activity transition → activity; active request →
  Play services location request), called through their public functions with the real Play services classes.
- **End-to-end (manual, on the device)**: `dumpsys location` on the reference device; the verify stage has no surface
  for it (`no-feature-path.md`).
- **Review**: README content, checked by reading the file.

## Example values (all fake)

Those of the #83 catalogue: `T0` = 1000000000000 ms; 1 min = 60000 ms, 10 min = 600000 ms; `Pk` = (`lat`
10.0 + 0.0005·k, `lon` 20.0), consecutive `Pk` about 55.6 m apart; `NEAR0` = (10.0004, 20.0), about 44.5 m from `P0`;
`FAR1` = (10.0009, 20.0), about 44.5 m from `P1`. Readings have `acc` 25.0 and `prov` "fused" (active) or "gps"
(passive), with reading time equal to delivery time unless said otherwise. "With permissions" and "with recognition"
as in #83; Google Play services present unless the case says otherwise. "Moving request" = one active request of kind
`balanced`, interval at most 300000 ms, minimum distance 50 m.

## Existing cases changed

| ID | Change |
|---|---|
| TC-148 (#83) | Then becomes: the server fixes after the stop point are `P1` only; 0 active requests from the stop point until T0+300000 (also after the passive `NEAR0`); right after the passive `P1` exactly one moving request is open (FR-TRACKING-026). |
| TC-155 (#83) | Then becomes: the one-shot source counted one high-accuracy request and `last.json` holds `HI`; from T0+205000 until T0+300000 there are 0 tracking active requests; the passive `P3` at T0+300000 reaches the server and right after it exactly one moving request is open (FR-TRACKING-026; `P3` is 50 m or more from the stop point). |
| TC-145 (#83) | Also proves FR-TRACKING-010 (no-movement timeout does not apply): its one hour without readings passes six 10-min limits and the one active request stays open throughout. |
| TC-170 (#83) | The README also describes: the moving request does not wait for an accurate location; going still by no-movement timeout after 10 min; resuming moving by a passive reading at 50 m or more (FR-TRACKING-022). |
| TC-171 (#83) | The manual checklist also has the step of TC-186 (FR-TRACKING-023). |
| TC-173 (#83) | The report also includes TC-174…TC-185; each takes under 5 s of real time (the 10-min and 1-h waits are virtual). |

## Going still by no-movement timeout (integration, JVM)

| ID | FR | UC | Level | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|---|
| TC-174 | FR-TRACKING-025, FR-TRACKING-007, FR-TRACKING-008, FR-TRACKING-020 | UC-TRACKING-008 steps 1–6 | Integration (JVM) | With permissions, with recognition; no activity is ever reported | In separate runs: boot start; restart in a new process. Active `P0` at T0+60000; active `NEAR0` at T0+120000; virtual time to T0+600000; the open stop request receives `NEAR0` at T0+601000; virtual time to T0+4200000 | At T0+599999 exactly one active request is open and it is the moving request. At T0+600000 the moving request is closed. The server fixes are `P0` then `NEAR0` with `ts` 1000000601000 (the stop point; the earlier `NEAR0` at T0+120000 is not sent). From T0+601000 to T0+4200000 there are 0 active requests and the passive listener stays registered | Started already still and never notified (the bug); a first point without a previous one does not restart the count; a reading under 50 m does not restart it; stop point stored though under 50 m; still for 1 h after |
| TC-175 | FR-TRACKING-025, FR-TRACKING-007, FR-TRACKING-020 | UC-TRACKING-008 E1, step 6 | Integration (JVM) | With permissions, with recognition; no activity is ever reported; boot start | No reading is ever delivered (the stop request never answers); virtual time to T0+4200000 | At T0+629999 one active request is open; at T0+630000 there are 0 active requests and there remain 0 until T0+4200000; the server received no fix; the queue count is 0 | Empty: no reading at all; limit 10 min 30 s exactly |
| TC-176 | FR-TRACKING-025 | UC-TRACKING-008 step 3, A2 | Integration (JVM) | With permissions, with recognition; no activity is ever reported; boot start | Active `P0` at T0+60000; in separate runs `P1` arrives as an active reading or as a passive reading at T0+300000; active `FAR1` at T0+500000; virtual time to T0+930000 with the stop request never answering | At T0+600000 and at T0+899999 exactly one active request is open and it is the moving request; at T0+930000 there are 0 active requests; the server fixes are `P0`, `P1` (`FAR1`, 44.5 m from `P1`, is not sent) | A point at 50 m or more restarts the count, active or passive; a later reading under 50 m does not |
| TC-177 | FR-TRACKING-025 | UC-TRACKING-008 step 1 | Integration (JVM) | With permissions, with recognition; no activity is ever reported; boot start | Active `P0` at T0+590000; virtual time to T0+630000 with the stop request never answering | At T0+630000 there are 0 active requests; the server fixes are `P0` only | The first point near the limit does not delay it (no previous point) |
| TC-178 | FR-TRACKING-025, FR-TRACKING-008 | UC-TRACKING-008 A1, UC-TRACKING-002 A4 | Integration (JVM) | With permissions, with recognition; boot start; active `P0` at T0+60000 | Report `STILL` at T0+120000; the stop request receives `NEAR0` at T0+121000; report `STILL` again at T0+700000; virtual time to T0+1300000 | The server fixes are `P0`, `NEAR0`; from T0+121000 to T0+1300000 there are 0 active requests; no request is opened at T0+600000, T0+700000 or later | `STILL` before the timeout goes still at once; no second stop by timeout or by a repeated `STILL` while still |

## Resuming after going still (integration and unit, JVM)

| ID | FR | UC | Level | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|---|
| TC-179 | FR-TRACKING-009, FR-TRACKING-025, FR-TRACKING-020 | UC-TRACKING-008 step 9, UC-TRACKING-002 steps 7–8 | Integration (JVM) | With permissions, with recognition; boot start; no activity reported; still by no-movement timeout as in TC-175 (0 active requests at T0+630000) | In separate runs report `UNKNOWN` (leaves `STILL`), `WALKING` or `IN_VEHICLE` at T0+1200000; active `P1` at T0+1260000; virtual time to T0+1830000 with the next stop request never answering | Right after the report exactly one active request is open and it is the moving request; `P1` reaches the server; at T0+1799999 the moving request is still open; at T0+1830000 there are 0 active requests | Resume from still by timeout; the count starts again on resuming (T0+1200000 + 10 min) |
| TC-180 | FR-TRACKING-009 | UC-TRACKING-002 step 7, UC-TRACKING-008 step 9 | Unit (JVM) | The Play services activity recognition adapter's mapping from a transition to an activity | Map: exit `STILL`; enter `STILL`; enter `WALKING`; enter `IN_VEHICLE` | Exit `STILL` gives `UNKNOWN` (not `STILL`); enter `STILL` gives `STILL`; enter `WALKING` gives `WALKING`; enter `IN_VEHICLE` gives `IN_VEHICLE`; the registered transitions include exit `STILL` | "Leaves `STILL`" counts as moving |
| TC-181 | FR-TRACKING-026, FR-TRACKING-011, FR-TRACKING-020 | UC-TRACKING-008 A3, A4, UC-TRACKING-003 step 6, A2 | Integration (JVM) | With permissions, with recognition; boot start; active `P0` at T0+60000 stored. In separate runs still by: no-movement timeout (stop request never answers, 0 active requests at T0+630000); `STILL` at T0+120000 (stop request never answers, 0 active requests at T0+150000) | Passive `NEAR0` at T0+700000; passive `P1` at T0+800000; active `P2` at T0+860000 | After `NEAR0`: still 0 active requests and the server fixes are `P0` only. Right after `P1`: exactly one active request, the moving request. At the end the server fixes are `P0`, `P1` (`prov` "gps", `ts` 1000000800000), `P2` | Passive under 50 m keeps still; passive at 50 m or more resumes from either kind of still and is stored |
| TC-182 | FR-TRACKING-026 | UC-TRACKING-003 step 6 | Integration (JVM) | With permissions, with recognition; report `WALKING` at T0; active `P0` at T0+60000 | Passive `P1` at T0+120000 | Exactly one active request open before and after `P1` (no second moving request); the server fixes are `P0`, `P1` | Passive at 50 m or more while already moving changes nothing |
| TC-183 | FR-TRACKING-010 | UC-TRACKING-008 A5 | Integration (JVM) | With permissions; in separate runs: recognition unavailable for lack of permission; no Google Play services | Boot start; active `P0` at T0+60000 and active `NEAR0` at T0+120000; virtual time to T0+1800000 | From T0 to T0+1800000 exactly one active request is open (kind `balanced` without permission, platform `network` without Google Play services); the server fixes are `P0` only | No-movement timeout does not apply without recognition |

## No accurate-location wait (unit and integration, JVM)

| ID | FR | UC | Level | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|---|
| TC-184 | FR-TRACKING-027, FR-TRACKING-020 | UC-TRACKING-001 step 2, UC-TRACKING-008 step 1 | Unit (JVM) | The Play services tracking adapter's public mapping from an active request to the Play services location request | Map the moving request (`balanced`, 300000 ms, 50 m) and every active request the tracking provider recorded in TC-174 (moving and stop) | Each built request has `waitForAccurateLocation` false and priority `PRIORITY_BALANCED_POWER_ACCURACY` (102), never `PRIORITY_HIGH_ACCURACY` (100); the moving one has interval 300000 ms and minimum update distance 50.0 m | Default of the builder overridden; moving and stop requests |
| TC-185 | FR-TRACKING-027 | UC-TRACKING-008 step 7 | Integration (JVM) | The runs of TC-174, TC-179 and TC-181 | Read every active request the tracking provider recorded | Every one is of kind `balanced`; none is of a high-accuracy kind | Through moving, stop, timeout and resume |

## End-to-end on the device (manual checklist)

Reference device (Android 14) with root, `ACTIVITY_RECOGNITION` granted by the agent (#82).

| ID | FR | UC | Level | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|---|
| TC-186 | FR-TRACKING-025, FR-TRACKING-027, FR-TRACKING-023 | UC-TRACKING-008, UC-TRACKING-007 step 5.7 | End-to-end | Device lying on a table, untouched | Restart the service (`su -c am force-stop com.jorge.locator`, then let it restart, or reboot); do not touch it; `su -c dumpsys location` at about 1 min, 11 min and 30 min | At 11 min and 30 min no active request of `com.jorge.locator` is listed (a passive one may appear); in none of the three outputs is there a `gps` provider or high-accuracy request of `com.jorge.locator` | Already still at start; GPS never switched on |
| TC-187 | FR-TRACKING-009, FR-TRACKING-026 | UC-TRACKING-008 step 9 | End-to-end | State at the end of TC-186 | Pick the device up and walk 5 min; `su -c dumpsys location` | An active request of `com.jorge.locator` is listed, with balanced power accuracy | Resume after still by timeout |

## Coverage

| FR | Cases |
|---|---|
| FR-TRACKING-009 | TC-179, TC-180, TC-187 (and TC-143, TC-144, TC-164 of #83) |
| FR-TRACKING-025 | TC-174, TC-175, TC-176, TC-177, TC-178, TC-179, TC-186 |
| FR-TRACKING-026 | TC-181, TC-182, TC-187, TC-148 and TC-155 (changed) |
| FR-TRACKING-027 | TC-184, TC-185, TC-186 (and TC-126 of #83) |
| FR-TRACKING-010 | TC-183, TC-145 (changed) |
| FR-TRACKING-020 | items 11 → TC-174, TC-175, TC-176; 12 → TC-179, TC-181; 13 → TC-183; 14 → TC-184, TC-185 |
| FR-TRACKING-022, FR-TRACKING-023 | TC-170, TC-171 (changed), TC-186 |

Flows: "arranque ya quieto" (UC-TRACKING-008) end to end by TC-186 and in the JVM by TC-174–TC-178; resuming
(UC-TRACKING-002 step 7, UC-TRACKING-008 step 9, A3) by TC-187 and TC-179–TC-182; no accurate-location wait
(UC-TRACKING-001 step 2) by TC-184–TC-186.
