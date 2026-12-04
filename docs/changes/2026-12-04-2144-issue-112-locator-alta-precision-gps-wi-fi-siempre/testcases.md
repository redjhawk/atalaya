# Test cases: issue #112, high accuracy in motion (locator)

All cases are JVM tests of the `locator` component, with fakes for the location source, activity recognition, battery
and clock (no real time, no device). Level "integration" means the real tracking service core driven through the
harness (`TrackingHarness`) with the real queue and fake collaborators at the edges. Coordinates are fictitious. The
hybrid-accuracy tests (`Hybrid*Test.kt`) are retired by this change; the cases below replace them.

Notation: HIGH = `PRIORITY_HIGH_ACCURACY`, BAL = `PRIORITY_BALANCED_POWER_ACCURACY`.

| TC | Covers | Level | Given / When / Then | Corner cases |
|---|---|---|---|---|
| TC-001 | FR-HIACC-001, FR-HIACC-002, FR-HIACC-012.1, UC-HIACC-001 | integration | Given normal tracking, Play services, location and activity permissions granted. When the service starts. Then exactly one active request, priority HIGH, interval at most 5 min, min distance 50 m, `waitForAccurateLocation` false. | Expected values are literals (300000 ms, 50 m), not read from constants. |
| TC-002 | FR-HIACC-001, FR-HIACC-012.4, UC-HIACC-001 | integration | Given still (no active request). When an activity other than `STILL` is reported. Then one active request, HIGH, 5 min / 50 m. | Repeat of the same activity does not open a second request. |
| TC-003 | FR-HIACC-001, FR-HIACC-012.4 | integration | Given still. When a passive reading arrives 50 m or more from the last point. Then moving, one HIGH request. | A reading at 49 m leaves it still with no request. |
| TC-004 | FR-HIACC-001 | integration | Given activity permission granted late while moving (FR-TRACKING-028). When the grant arrives. Then one HIGH request, none duplicated. | Grant arrives twice. |
| TC-005 | FR-HIACC-001, FR-HIACC-012.6, UC-HIACC-003 | integration | Given reduced tracking and moving. When the battery rises back so tracking is normal again. Then the BAL 15 min request ends and one HIGH 5 min / 50 m request is the only one active. | Battery at the exact threshold; device still at the switch has no request. |
| TC-006 | FR-HIACC-003, FR-HIACC-004, FR-HIACC-012.2, UC-HIACC-001 | integration | Given moving with a HIGH request. When readings with `acc` 8, 150 and 12 arrive in order. Then three points are queued with those `acc` values and coordinates, the request object is the same one, never removed or replaced, and request count stays 1. | `acc` 100 and 101 (old hybrid threshold), `acc` 0; three consecutive `acc` ≤ 50 after 150 do not lower it. |
| TC-007 | FR-HIACC-004 | integration | Given moving. When a reading is less than 50 m from the previous point. Then it is still stored as a point (FR-TRACKING-005, FR-TRACKING-012). | Reading with no `acc`. |
| TC-008 | FR-HIACC-005, FR-HIACC-006, FR-HIACC-012.3, UC-HIACC-002 | integration | Given moving with a HIGH request. When the activity becomes `STILL`. Then the moving request is gone and a single stop-point request is open, HIGH, without waiting for an accurate location. When its reading arrives. Then it is stored as a point and no request remains active. | Reading less than 50 m from the previous point is still stored; the reading `acc` is 150 and is stored anyway. |
| TC-009 | FR-HIACC-005, FR-HIACC-006, FR-HIACC-012.3 | integration | Given moving. When no movement is detected for the no-movement period so it goes still. Then same outcome as TC-008: HIGH stop-point request, then no active request after the reading. | Both trigger paths (activity and no-movement) are covered. |
| TC-010 | FR-HIACC-005, FR-HIACC-006, FR-HIACC-012.3, UC-HIACC-002 | integration | Given a stop-point request open. When the fake clock advances 30 s with no reading. Then no stop point is stored and no request is active. | Clock at 29 s: request still open; a reading arriving after the 30 s expiry is not stored. |
| TC-011 | FR-HIACC-006, FR-HIACC-010 | integration | Given still after the stop point (reading or timeout). When time passes and a still activity is repeated. Then the number of active requests stays 0. | Repeated `STILL` while already still opens no stop-point request. |
| TC-012 | FR-HIACC-007, FR-HIACC-012.8 | integration | Given every transition in turn: start to moving, moving to still, still to moving, moving to reduced, reduced to normal, still to moving, moving to still quickly followed by moving again before the stop-point reading. When each happens. Then the fake source never records more than one active tracking request at any moment (peak count 1). | Moving again while the stop-point request is open leaves only the HIGH moving request; the stop-point reading arriving afterwards is not duplicated or left active. |
| TC-013 | FR-HIACC-008, FR-HIACC-012.5, UC-HIACC-003 | integration | Given reduced tracking (battery low), Play services, moving. When the service runs. Then one request, BAL, 15 min, never HIGH. When a reading with `acc` 150 arrives. Then the request is unchanged. | Reading is still stored as a point; `acc` 8 does not raise it. |
| TC-014 | FR-HIACC-008, FR-HIACC-012.5, UC-HIACC-003 | integration | Given reduced tracking and moving. When it goes still. Then the stop-point request is BAL and no HIGH request is ever recorded; after the reading no request remains. | Timeout at 30 s in reduced mode leaves no request. |
| TC-015 | FR-HIACC-007, FR-HIACC-008, FR-HIACC-012.5, UC-HIACC-003 | integration | Given normal tracking moving with a HIGH request. When the battery drops to reduced mode. Then the HIGH request ends and one BAL 15 min request replaces it, with at most one active at any time. | Battery drop while the stop-point HIGH request is open: it ends and no request remains active if still, or one BAL if moving. |
| TC-016 | FR-HIACC-009, FR-HIACC-012.7 | integration | Given no Play services. When tracking starts moving. Then the platform `NETWORK_PROVIDER` is requested with 5 min / 50 m; no `gps` provider request is recorded. | Provider list recorded by the fake never contains `gps`. |
| TC-017 | FR-HIACC-009, FR-HIACC-012.7 | integration | Given no Play services and moving. When it goes still. Then the stop-point request uses `NETWORK_PROVIDER`, never `gps`, and ends after the reading or 30 s. | Reduced tracking without Play services keeps using the network provider. |
| TC-018 | FR-HIACC-001, FR-HIACC-002 | unit | Given the mapping from the app's request description to the Play services request (`FusedRequestMappingTest`). When HIGH moving, BAL reduced and stop-point descriptions are mapped. Then the HIGH one has priority `PRIORITY_HIGH_ACCURACY` (literal 100), interval 300000 ms, min distance 50 m, `waitForAccurateLocation` false; BAL maps to `PRIORITY_BALANCED_POWER_ACCURACY` (literal 102) with 15 min. | Stop-point request maps to HIGH in normal and BAL in reduced. |
| TC-019 | FR-HIACC-010 | integration | Given the fake source records priority per request. When a whole day is simulated: start, move, stop, still, move, one-shot fix. Then HIGH tracking requests exist only in normal tracking with Play services, while moving or while the stop-point request is open; none while still after the stop point. | The one-shot fix request is excluded from this check (FR-ONESHOT unchanged). The real `dumpsys` check is manual (TC-023). |
| TC-020 | FR-HIACC-011 | integration | Given captured logs. When any flow of TC-001 to TC-017 runs with readings at fictitious coordinates. Then no log line contains the latitude or longitude text of any reading. | Includes the stop-point reading and the timeout path. |
| TC-021 | FR-HIACC-013 | unit | Given the test sources of this change. When searched for coordinate literals. Then all coordinates are fictitious (such as 10.0000, 20.0000), none from a real location. | Checked in review of the test files. |
| TC-022 | FR-HIACC-014, UC-HIACC-001, UC-HIACC-002, UC-HIACC-003 | unit | Given `apps/locator/README.md`. When read. Then it describes HIGH in movement (5 min, 50 m, no wait for accurate location), no change by `acc`, HIGH stop point, no active request when still, never HIGH in reduced tracking, network location without Play services; the text "after `acc` > 100 m" and "3 readings ≤ 50 m" hybrid description is gone. | Review checklist; no automated test. |
| TC-023 | FR-HIACC-015, FR-HIACC-010, UC-HIACC-004 | unit | Given the manual checklist in the README. When read. Then it has the three items: `dumpsys location` shows a HIGH request while moving; none after the stop point; a day of use with `dumpsys batterystats` as in #89 plus review of the panel day trace. The line on `gps` requests now reads "outside the one-shot and high accuracy in motion", and no FR-HYBRID-013 hybrid items remain. | Review checklist; the device checks themselves are manual and outside CI. |
| TC-024 | FR-HIACC-012 | integration | Given the whole JVM suite. When `assembleDebug lintDebug testDebugUnitTest` runs. Then it passes with no device or emulator, no real-time waiting, and the retired hybrid tests (`HybridRaiseTest`, `HybridLowerTest`, `HybridStillTest`, `HybridEdgesTest`) no longer exist or are replaced by TC-001 to TC-017. | Existing `FR-TRACKING`, `FR-LOWBATT` and `FR-ONESHOT` tests still pass, with the cases whose expectation changed (balanced to high in normal tracking) updated. |

## Coverage

| Requirement | Cases |
|---|---|
| FR-HIACC-001 | TC-001, TC-002, TC-003, TC-004, TC-005, TC-018 |
| FR-HIACC-002 | TC-001, TC-018 |
| FR-HIACC-003 | TC-006 |
| FR-HIACC-004 | TC-006, TC-007 |
| FR-HIACC-005 | TC-008, TC-009, TC-010 |
| FR-HIACC-006 | TC-008, TC-009, TC-010, TC-011 |
| FR-HIACC-007 | TC-012, TC-015 |
| FR-HIACC-008 | TC-013, TC-014, TC-015 |
| FR-HIACC-009 | TC-016, TC-017 |
| FR-HIACC-010 | TC-011, TC-019, TC-023 |
| FR-HIACC-011 | TC-020 |
| FR-HIACC-012 | TC-001 to TC-017, TC-024 |
| FR-HIACC-013 | TC-021 |
| FR-HIACC-014 | TC-022 |
| FR-HIACC-015 | TC-023 |

| Use case | Cases |
|---|---|
| UC-HIACC-001 | TC-001, TC-002, TC-006, TC-022 |
| UC-HIACC-002 | TC-008, TC-010, TC-022 |
| UC-HIACC-003 | TC-005, TC-013, TC-014, TC-015, TC-022 |
| UC-HIACC-004 | TC-023 |
