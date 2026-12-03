# Test cases: issue #98, activity recognition granted with tracking already running

Specification: `docs/specifications/locator-tracking/functional.md` (FR-TRACKING-025…027, and FR-TRACKING-010 as
corrected by #98). Use cases: UC-TRACKING-008 (new), UC-TRACKING-002 A2 and UC-TRACKING-007 (changed).

The catalogue of #83 ends at TC-173. This change keeps every earlier case, adjusts two (section "Existing cases
changed") and adds TC-174 onwards. Only the locator changes; there is no server or panel case
(`no-feature-path.md`).

## Levels and boundaries

As in the #83 catalogue (`docs/changes/2026-12-02-2220-issue-83-79-locator-rastreo-continuo-por-movimie/testcases.md`):

- **Integration (JVM)**: `apps/locator/app/src/test/`, the real location service core with the real offline queue,
  sender and `last.json` cache over a temporary files directory, a real OkHttp client and the local test server
  (OkHttp `MockWebServer`, echo `200`). Start events: **shell command**, **boot start**, **restart**, **dismissal**,
  **other start** (the agent's start intent is an other start); **fix command** is `REQUEST_LOCATION` from the command
  channel (#31). «Actualizar ahora» reaches the service as a shell command start (#26).
- **Boundaries faked** (and only these): activity recognition, tracking location provider (records every active
  request opened and closed, and the passive listener), one-shot location source, notification surface, permission
  state, connectivity, clock and virtual time.
- **Granting the permission** in a JVM case means only that the fake permission state now reports
  `ACTIVITY_RECOGNITION` as granted. Android sends the locator no event when a runtime permission is granted, so the
  test delivers none: no start, no command, no callback.
- **"Active requests"** are the open requests of the tracking provider other than the passive listener. **"Requests
  opened"** counts every active request the provider has seen opened since T0.
- **End-to-end (manual)**: the reference device with root; the checklist of `apps/locator/README.md`.
- **Review**: README content, checked by reading the file.

## Example values (all fake)

Those of the #83 catalogue: `T0` = 1000000000000 ms; 5 min = 300000 ms; 1 h = 3600000 ms; `IDLE` = «Rastreo activo»,
`BUSY` = «Obteniendo la ubicación»; `PREV` `last.json`; `HI` (`lat` 1.234567, delivered 5000 ms after the one-shot
asks); grid `P0` = (10.0, 20.0), `P1` = (10.0005, 20.0), `P2` = (10.001, 20.0); `NEAR0` = (10.0004, 20.0). A reading
"`Pk` at t" has `acc` 25.0, `prov` "fused" and reading time t.

- **"Without recognition permission"**: fine and coarse location and notifications granted, `ACTIVITY_RECOGNITION` not
  granted; Google Play services present unless the case says otherwise.
- **"Late-grant start"**: without recognition permission; boot start at T0; active reading `P0` at T0+30000 stored
  (it reached the server); `ACTIVITY_RECOGNITION` granted at T0+60000.

## Existing cases changed

| ID | Change |
|---|---|
| TC-146 (#83) | Unchanged and still valid: a restart after the grant also uses recognition. It no longer proves the whole of FR-TRACKING-010, whose "granted later" part TC-174 and TC-175 now prove (FR-TRACKING-025). |
| TC-173 (#83) | The build report also includes TC-174…TC-181, each under 5 s of real time (the 5 min and 1 h waits are virtual). |

## Late grant (integration, JVM)

| ID | FR | UC | Level | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|---|
| TC-174 | FR-TRACKING-025, FR-TRACKING-010, FR-TRACKING-007, FR-TRACKING-008, FR-TRACKING-020 | UC-TRACKING-008 steps 1–6, UC-TRACKING-002 A2 | Integration (JVM) | Late-grant start | No start, command or dismissal after T0; virtual time to T0+360000 (5 min after the grant); report `STILL` at T0+360000; the stop request receives `NEAR0` with reading time T0+363000 at T0+363000; virtual time to T0+3960000 | Just before `STILL` exactly one active request is open, kind `balanced`, interval at most 300000 ms, minimum distance 50 m; the server fixes are exactly `P0` then `NEAR0` (`lat` 10.0004, `ts` 1000000363000); from T0+363000 to T0+3960000 there are 0 active requests and the passive listener stays registered; the service is still running | No order at all, worst case of 5 min of the clock, one hour still afterwards |
| TC-175 | FR-TRACKING-025, FR-TRACKING-026, FR-TRACKING-020 | UC-TRACKING-008 A1 | Integration (JVM) | Late-grant start | In separate runs, at T0+60000 right after the grant and without advancing the clock: (a) shell command with `HI` 5000 ms later; (b) fix command with `HI` 5000 ms later; (c) other start without parameters. Then report `STILL` at T0+70000; the stop request receives `NEAR0` with reading time T0+73000 at T0+73000; virtual time to T0+80000 | In every run: `NEAR0` (`lat` 10.0004, `ts` 1000000073000) reached the server exactly once; at T0+80000 there are 0 active requests; `P0` reached the server exactly once in the whole run. In (a) and (b) `last.json` holds the `HI` fix (`lat` 1.234567) and the notification text sequence is `IDLE` → `BUSY` → `IDLE` on one notification id | Each kind of order; recognition used before any 5-min mark of the clock; the order is still served as usual |
| TC-176 | FR-TRACKING-026 | UC-TRACKING-008 step 3, postconditions | Integration (JVM) | Late-grant start; notification `IDLE` shown at T0 | Virtual time to T0+360000 with no order; active reading `P1` at T0+400000; report `STILL` at T0+420000; the stop request receives `P2` with reading time T0+423000 at T0+423000 | From T0 to T0+420000 the requests opened are exactly 1 (the moving request opened at boot, never closed before `STILL`) and at every observation at most 1 active request is open; the server fixes are exactly `P0`, `P1`, `P2` in that order, each once; one notification id throughout, never shown again after T0, text `IDLE` at T0+60000, T0+360000 and T0+423000 | Grant does not restart tracking: no reopened request, no lost or duplicated point, no new notification |
| TC-177 | FR-TRACKING-026, FR-TRACKING-025 | UC-TRACKING-008 A1, postconditions | Integration (JVM) | Late-grant start | After the grant, in order: three shell commands at T0+70000, T0+80000, T0+90000 (each with `HI` 5000 ms later), two fix commands at T0+100000 and T0+110000, two other starts at T0+120000 and T0+121000; virtual time to T0+1800000 (several 5-min marks of the clock); report `STILL` at T0+1800000 with stop reading `NEAR0` at T0+1803000 | Until T0+1800000 at every observation exactly 1 active request is open; after the stop reading 0 active requests; exactly one stop point reached the server (`NEAR0` once); reporting `STILL` again at T0+1900000 opens no request and sends no fix | Repeated orders and repeated clock marks after the grant do not open a second request or give a second stop point |
| TC-178 | FR-TRACKING-025, FR-TRACKING-009 | UC-TRACKING-008 step 7 | Integration (JVM) | State at the end of TC-174 (still, stop point `NEAR0`) | Report `WALKING` at T0+3960000; active reading `P2` at T0+4020000 | Right after `WALKING` exactly one active request is open, kind `balanced`, interval at most 300000 ms, minimum distance 50 m; `P2` (`lat` 10.001) reached the server | Movement resumes after a late-grant stop |
| TC-179 | FR-TRACKING-025, FR-TRACKING-007 | UC-TRACKING-008 E1 | Integration (JVM) | Late-grant start | Virtual time to T0+360000; report `STILL` at T0+360000; the stop request never answers; virtual time to T0+400000 | At T0+389999 one active request is open; at T0+390000 there are 0 active requests; the server fixes are `P0` only | No reading within 30 s for the stop point |
| TC-180 | FR-TRACKING-025, FR-TRACKING-010 | UC-TRACKING-008 A3 | Integration (JVM) | Without recognition permission and without Google Play services; boot start at T0 | `ACTIVITY_RECOGNITION` granted at T0+60000; a shell command at T0+70000; virtual time to T0+3600000; the test also tries to report `STILL` at T0+1000000 | From T0 to T0+3600000 exactly one active request stays open, kind platform `network`; requests opened are exactly 1; no stop request is opened | Permission without Google Play services changes nothing |
| TC-181 | FR-TRACKING-025, FR-TRACKING-010 | UC-TRACKING-002 A2 | Integration (JVM) | Without recognition permission; boot start at T0; the permission is never granted | Virtual time to T0+3600000 (twelve 5-min marks of the clock); the test also tries to report `STILL` at T0+1000000 | From T0 to T0+3600000 exactly one active request stays open, kind `balanced`; requests opened are exactly 1; no stop request is opened | The clock marks without a grant change nothing |

## End-to-end on the device (manual checklist)

Reference device (Android 14) with root, panel open on today's map.

| ID | FR | UC | Level | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|---|
| TC-182 | FR-TRACKING-027, FR-TRACKING-025, FR-TRACKING-026 | UC-TRACKING-008, UC-TRACKING-007 step 5.7 | End-to-end | `su -c pm revoke com.jorge.locator android.permission.ACTIVITY_RECOGNITION`; service started with `su -c am start-foreground-service -n com.jorge.locator/.LocationService` | `su -c pm grant com.jorge.locator android.permission.ACTIVITY_RECOGNITION` without opening the locator; leave the device on a table; after 10 min run `su -c dumpsys location` and reload today's map | `dumpsys location` lists no active request of `com.jorge.locator` (a passive one may appear); a new point near the table is on the map; the notification still says «Rastreo activo» and only one notification of the locator is visible | Real grant from a root shell, no restart, no order |

## Documentation

| ID | FR | UC | Level | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|---|
| TC-183 | FR-TRACKING-027 | UC-TRACKING-007 steps 1, 5.7 | Review | `apps/locator/README.md` on the branch | A developer reads it | It says that activity recognition granted while the service is already running is used at most 5 min later without restarting anything; its manual checklist has the step of TC-182 (start without the permission, grant from the root shell without touching the locator, device on the table, after 10 min no active request of the locator in `dumpsys location` and a stop point on the map) | — |

## Coverage

| FR | Cases |
|---|---|
| FR-TRACKING-010 (corrected) | TC-174, TC-180, TC-181, TC-146 |
| FR-TRACKING-025 | TC-174, TC-175, TC-177, TC-178, TC-179, TC-180, TC-181, TC-182 |
| FR-TRACKING-026 | TC-175, TC-176, TC-177, TC-182 |
| FR-TRACKING-027 | TC-182, TC-183 |
| FR-TRACKING-020 (item 11) | TC-174, TC-175 |

| UC | Cases |
|---|---|
| UC-TRACKING-008 | TC-174 (steps 1–6), TC-176 (step 3), TC-178 (step 7), TC-175 and TC-177 (A1), TC-180 (A3), TC-179 (E1), TC-182 |
| UC-TRACKING-002 A2 | TC-174, TC-181 |
| UC-TRACKING-007 steps 1, 2, 5.7 | TC-183, TC-173 (changed), TC-182 |

UC-TRACKING-008 A2 (already still when recognition starts) is TC-174: the first `STILL` arrives right after the
5-min mark. UC-TRACKING-008 E2 (permission revoked) is out of #98 and has no case.
