# Test cases: issue #26, locator one-shot fix with time limit, fallback and last-fix cache

Specifications: `docs/specifications/locator-one-shot/functional.md`,
`docs/specifications/locator-status-screen/functional.md` (FR-LOCSTATUS-012 and FR-LOCSTATUS-013, corrected by this
issue). Use cases: UC-ONESHOT-001…005, UC-LOCSTATUS-002.

The #25 catalogue (`docs/changes/2026-11-30-2229-issue-25-1-locator-esqueleto-con-pantalla-de-est/testcases.md`)
holds the locator's TC-001…TC-024. This change redefines TC-013…TC-016 (section "Existing cases changed") and adds
TC-025 onwards. The other #25 cases are unchanged. IDs keep their numbers.

## Levels and boundaries

- **Unit (JVM)**: `apps/locator/app/src/test/`, run by `testDebugUnitTest`, without device, emulator or Robolectric.
  The one-shot is driven through its public entry point (the one the location service calls on each start) and
  observed through the report it delivers and the cache it writes.
- **Boundaries faked in JVM tests** (and only these):
  - the **high-accuracy source**: per request, it answers with a reading at a chosen time, answers "no position",
    answers an error, or never answers;
  - the **last known position**: none, or a reading;
  - the **network location**: a reading at a chosen time, or never;
  - the **clock**: the injected clock. The time limit and the age of the last known position are measured with it.
    "At T0+X" means the test has advanced the injected clock (and the test's virtual coroutine time with it) to
    T0+X; nothing sleeps;
  - **battery and network state** (level, charging, network type, signal).
- **Integration (JVM, real file system)**: the cache is written to a real temporary directory (JUnit
  `TemporaryFolder`) that stands for the app's files directory, and read back as a file and parsed as JSON.
- **End-to-end (manual, on the device)**: the foreground service, `am start-foreground-service`, the notification,
  Google Play services, the platform location API and the Android file permissions cannot be driven from the JVM.
  These cases are the manual checklist of `apps/locator/README.md`; the verify stage has no surface for them (see
  `no-feature-path.md`).
- **Documentation check**: README content, checked by reading `apps/locator/README.md` at review.

## Example values (all fake)

- `T0` = 1000000000000 ms: the injected clock when the one-shot is requested.
- `HI` (high-accuracy reading): `lat` 1.234567, `lon` 2.345678, `acc` 4.5, `prov` "gps", reading time
  1000000004000. Unless a case says otherwise it is delivered at T0+5000, so its reading time differs from the clock
  at delivery.
- `LAST_2M` (last known, exactly 2 minutes old at T0+30000): `lat` -1.5, `lon` -2.5, `acc` 20.0, `prov` "fused",
  reading time 999999910000.
- `LAST_OLD` (last known, 2 minutes and 1 ms old at T0+30000): as `LAST_2M` with reading time 999999909999.
- `NET` (network location): `lat` 3.5, `lon` 4.5, `acc` 150.0, `prov` "network", reading time 1000000010000,
  delivered at T0+10000.
- Battery and network, unless a case says otherwise: `level` 72, `charging` false; `type` "mobile", `signal` -90.
- WiFi name, where a fake can carry one: `EXAMPLE-SSID`.
- Fix notation: `{lat, lon, acc, ts, prov}`. Sample notation: `{ts; level, charging; type, signal}`.

## Existing cases changed (unit, JVM)

FR-LOCSTATUS-012 now takes `ts` from the reading, never from the clock. The #25 cases TC-013…TC-016 are redefined.

| ID | FR | UC | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|
| TC-013 | FR-LOCSTATUS-012, FR-LOCSTATUS-013 | UC-LOCSTATUS-002 step 3 | Simulated reading `lat` 1.234567, `lon` 2.345678, `acc` 12.5, `prov` "gps", reading time 999999990000; injected clock fixed at 1000000000000 | A fix is produced from the reading | Fix is `{1.234567, 2.345678, 12.5, 999999990000, "gps"}`; the test finishes without waiting for real time | Clock and reading time differ, so a `ts` taken from the clock fails |
| TC-014 | FR-LOCSTATUS-012 | UC-LOCSTATUS-002 A1 | Reading time 1500000000000 (later than the clock); clock at 1000000000000 | A fix is produced | `ts` is 1500000000000 | Reading time after clock time: no clamping to the clock |
| TC-015 | FR-LOCSTATUS-012 | UC-LOCSTATUS-002 A1 | Reading `lat` -1.5, `lon` -2.5, `acc` 0.0, `prov` "network", reading time 999999999000; clock at 1000000000000 | A fix is produced | Fix is `{-1.5, -2.5, 0.0, 999999999000, "network"}` | Negative coordinates, zero accuracy, non-GPS provider pass unchanged |
| TC-016 | FR-LOCSTATUS-012, FR-LOCSTATUS-013 | UC-LOCSTATUS-002 step 4 | The same reading (reading time 999999990000); clock at 1000000000000, then set (not waited) to 1000000005000 | Two fixes are produced, one at each clock value | Both have `ts` 999999990000 | Repeated action: `ts` does not follow the clock |

## One-shot report (unit, JVM)

| ID | FR | UC | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|
| TC-025 | FR-ONESHOT-001, FR-ONESHOT-002, FR-ONESHOT-006, FR-ONESHOT-013, FR-LOCSTATUS-012, FR-LOCSTATUS-013 | UC-ONESHOT-001 steps 3–6, UC-ONESHOT-005 step 2 | High-accuracy source delivers `HI` at T0+5000; no last known; network never | A one-shot is requested at T0 | Exactly one report, delivered at T0+5000 (the clock reads 1000000005000, not T0+30000): fix `{1.234567, 2.345678, 4.5, 1000000004000, "gps"}`, sample `{1000000005000; 72, false; "mobile", -90}` | `ts` of the fix is the reading time, the sample's `ts` is the clock: they differ; no waiting for the time limit |
| TC-026 | FR-ONESHOT-002 | UC-ONESHOT-001 step 5 | High-accuracy delivers `HI` at T0+5000; last known `LAST_2M` and network `NET` are also available | A one-shot is requested at T0 | The report's fix is `{1.234567, 2.345678, 4.5, 1000000004000, "gps"}` | The fallback is not used when the high-accuracy reading arrives in time |
| TC-027 | FR-ONESHOT-001, FR-ONESHOT-002 | UC-ONESHOT-001 step 4 | High-accuracy delivers `HI` (reading time 1000000029000) at T0+29999; last known `LAST_2M` available | A one-shot is requested at T0 | One report at T0+29999 with fix `{1.234567, 2.345678, 4.5, 1000000029000, "gps"}` | Reading 1 ms before the time limit is still used |
| TC-028 | FR-ONESHOT-001, FR-ONESHOT-003, FR-ONESHOT-004, FR-ONESHOT-013, FR-ONESHOT-014, FR-ONESHOT-022, FR-LOCSTATUS-012 | UC-ONESHOT-002 steps 1–4, UC-ONESHOT-005 steps 2–3 | High-accuracy never answers; last known `LAST_2M`; network never | A one-shot is requested at T0 | One report at T0+30000: fix `{-1.5, -2.5, 20.0, 999999910000, "fused"}`, sample `{1000000030000; 72, false; "mobile", -90}`; the test's real elapsed time is under 5 s | Age exactly 2 minutes is used; source that never answers; no real waiting |
| TC-029 | FR-ONESHOT-003, FR-ONESHOT-004, FR-ONESHOT-013, FR-ONESHOT-014, FR-ONESHOT-022, FR-LOCSTATUS-012 | UC-ONESHOT-002 A1 | High-accuracy never answers; last known `LAST_OLD`; network delivers `NET` at T0+10000 | A one-shot is requested at T0 | One report at T0+30000: fix `{3.5, 4.5, 150.0, 1000000010000, "network"}`, sample `ts` 1000000030000 | Last known 1 ms older than 2 minutes is rejected; network obtained before the limit is kept until it |
| TC-030 | FR-ONESHOT-003, FR-ONESHOT-004 | UC-ONESHOT-002 A1 | High-accuracy never answers; no last known; network delivers `NET` at T0+10000 | A one-shot is requested at T0 | One report at T0+30000 with fix `{3.5, 4.5, 150.0, 1000000010000, "network"}` | Absent last known (empty) |
| TC-031 | FR-ONESHOT-003 | UC-ONESHOT-002 step 2 | High-accuracy never answers; last known `LAST_2M`; network delivers `NET` at T0+10000 | A one-shot is requested at T0 | The report's fix is `{-1.5, -2.5, 20.0, 999999910000, "fused"}` | Order: a recent last known wins over the network location |
| TC-032 | FR-ONESHOT-004 | UC-ONESHOT-002 step 3 | High-accuracy never answers; network never; last known as `LAST_2M` with `prov` set, in three runs, to "gps", "fused" and "network" | A one-shot is requested at T0 | The fix's `prov` is "gps", "fused" and "network" respectively; the other four fields equal `LAST_2M`'s | The last known keeps the provider it already had |
| TC-033 | FR-ONESHOT-004 | UC-ONESHOT-002 A1 | High-accuracy never answers; no last known; network delivers `NET` but with `prov` "fused" (as Play services labels a balanced-power result) | A one-shot is requested at T0 | The fix's `prov` is "network" | A network fix is always labelled `network` |
| TC-034 | FR-ONESHOT-003, FR-ONESHOT-004 | UC-ONESHOT-002 A2 | High-accuracy answers "no position" at T0+3000; last known with reading time 999999883000 (exactly 2 minutes old at T0+3000; it would be too old at T0+30000); network delivers `NET` at T0+10000 | A one-shot is requested at T0 | One report at T0+3000: fix `{-1.5, -2.5, 20.0, 999999883000, "fused"}`, sample `ts` 1000000003000 | Fallback applied at once, not at the limit; age measured when the fallback is applied |
| TC-035 | FR-ONESHOT-003 | UC-ONESHOT-002 A2 | High-accuracy answers an error at T0+3000; no last known; network delivers `NET` (reading time 1000000012000) at T0+12000 | A one-shot is requested at T0 | One report at T0+12000: fix `{3.5, 4.5, 150.0, 1000000012000, "network"}`, sample `ts` 1000000012000 | Error counts as no answer; the report does not wait for T0+30000 once the network location arrives |
| TC-036 | FR-ONESHOT-001, FR-ONESHOT-003, FR-ONESHOT-005 | UC-ONESHOT-003 A1 | High-accuracy answers "no position" at T0+3000; last known `LAST_OLD`; network never | A one-shot is requested at T0 | One report at T0+30000 without fix, sample `ts` 1000000030000 | Waits for the network location only up to the limit |
| TC-037 | FR-ONESHOT-001, FR-ONESHOT-005, FR-ONESHOT-006, FR-ONESHOT-013, FR-ONESHOT-014 | UC-ONESHOT-003 steps 1–2, UC-ONESHOT-005 step 2 | High-accuracy never answers; no last known; network never; battery `level` 0, `charging` true; network `type` "none" | A one-shot is requested at T0 | One report at T0+30000 (not earlier, not later): no fix, sample `{1000000030000; 0, true; "none", no signal}`; real elapsed time under 5 s | Empty: no position from any source; battery at 0 |
| TC-038 | FR-ONESHOT-006 | UC-ONESHOT-001 step 6 | `HI` delivered at T0+5000; battery and network varied over runs: (100, true; "wifi", -60), (50, false; "wifi", no signal), (50, false; "mobile", -150), (50, false; "mobile", 0), (50, false; "none" while the fake also offers signal -80) | A one-shot is requested at T0 | Samples: `{…; 100, true; "wifi", -60}`, `{…; 50, false; "wifi", no signal}`, `{…; 50, false; "mobile", -150}`, `{…; 50, false; "mobile", 0}`, `{…; 50, false; "none", no signal}` | Level and signal at their bounds; optional signal absent; no signal with `none` |
| TC-039 | FR-ONESHOT-006 | UC-ONESHOT-002 step 4 | High-accuracy never answers; last known `LAST_2M`; battery 33, false; network "wifi", -70 | A one-shot is requested at T0 | Sample `{1000000030000; 33, false; "wifi", -70}` | The sample is present in the fallback case too (TC-025 and TC-037 cover the other two) |
| TC-040 | FR-ONESHOT-007 | UC-ONESHOT-001 step 6, UC-ONESHOT-003 step 2 | Network "wifi", -60; where the network fake can carry a WiFi name, it is `EXAMPLE-SSID`; run once with `HI` at T0+5000 and once with no position | A one-shot is requested at T0 | The report's network part holds only `type` "wifi" and `signal` -60; neither the report's text form nor `last.json` contains `EXAMPLE-SSID` | With and without fix |
| TC-041 | FR-ONESHOT-001 | UC-ONESHOT-001 postconditions | High-accuracy delivers `HI` at T0+5000 and a second reading (`lat` 9.0) at T0+6000 | A one-shot is requested at T0 and the clock reaches T0+40000 | Exactly one report, with fix `lat` 1.234567 | Repeated answers from the source give one report |
| TC-042 | FR-ONESHOT-001 | UC-ONESHOT-002 postconditions | High-accuracy answers late, with `HI`, at T0+31000; last known `LAST_2M` | A one-shot is requested at T0 and the clock reaches T0+40000 | Exactly one report, at T0+30000, with fix `prov` "fused"; `last.json` holds that fix, not `HI` | A reading after the time limit is ignored |
| TC-043 | FR-ONESHOT-021 | UC-ONESHOT-001 A2 | High-accuracy delivers `HI` at T0+5000 | A one-shot is requested at T0 and requested again at T0+2000 | Exactly one report (fix `lat` 1.234567, at T0+5000); the high-accuracy source received a single request; `last.json` holds that fix | Concurrent request while one is in flight |
| TC-044 | FR-ONESHOT-021 | UC-ONESHOT-001 A2 | A first one-shot finished with `HI`; the high-accuracy source now delivers a reading `lat` 7.5 at the next request | A one-shot is requested again after the first report | A second report with fix `lat` 7.5; `last.json` holds `lat` 7.5 | A request after the one-shot ended starts a new one |

## Last-fix cache (integration, JVM with a real temporary directory)

| ID | FR | UC | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|
| TC-045 | FR-ONESHOT-008, FR-ONESHOT-015 | UC-ONESHOT-001 step 7, UC-ONESHOT-004 step 2 | Empty files directory; `HI` delivered at T0+5000 | A one-shot runs | The directory contains `last.json`, which parses to an object with exactly the keys `lat`, `lon`, `acc`, `ts`, `prov` and the values 1.234567, 2.345678, 4.5, 1000000004000 (integer), "gps" | No previous cache; no extra keys |
| TC-046 | FR-ONESHOT-008, FR-ONESHOT-010 | UC-ONESHOT-002 step 5 | `last.json` contains exactly `{"error":"no_fix"}`; high-accuracy never answers; no last known; network `NET` | A one-shot runs | `last.json` parses to exactly `{"lat":3.5,"lon":4.5,"acc":150.0,"ts":1000000010000,"prov":"network"}`; no `error` key | Replacing a no-fix cache with a fallback fix |
| TC-047 | FR-ONESHOT-009, FR-ONESHOT-010, FR-ONESHOT-015 | UC-ONESHOT-003 step 3, UC-ONESHOT-004 A1 | `last.json` holds the fix of TC-045; no position from any source | A one-shot runs | `last.json` parses to exactly `{"error":"no_fix"}`: one key, no `lat` and no trailing bytes from the longer previous content | Shorter content replaces longer content entirely |
| TC-048 | FR-ONESHOT-010 | UC-ONESHOT-004 A2 | A reader thread reads `last.json` in a loop | 200 one-shots run one after another, alternating `HI` (fix) and no position (no fix) | Every read is either exactly the TC-045 object or exactly `{"error":"no_fix"}`; no read is empty, partial or unparsable | Concurrent reader during writes |
| TC-049 | FR-ONESHOT-012, FR-ONESHOT-010 | UC-ONESHOT-001 E1, UC-ONESHOT-002 E1 | `last.json` holds `{"error":"no_fix"}` and the files directory is made read-only; `HI` delivered at T0+5000 | A one-shot runs | The report is delivered with fix `{1.234567, 2.345678, 4.5, 1000000004000, "gps"}`; the one-shot completes without throwing; `last.json` still holds exactly `{"error":"no_fix"}` | Unwritable cache with a fix |
| TC-050 | FR-ONESHOT-012 | UC-ONESHOT-003 E1 | The path given as files directory is a regular file (no directory can be created there); no position from any source | A one-shot runs | The report is delivered without fix at T0+30000; the one-shot completes without throwing | Unwritable cache without a fix |
| TC-051 | FR-ONESHOT-008, FR-ONESHOT-011 | UC-ONESHOT-004 step 1 | The one-shot is given a temporary directory as the app's files directory | A one-shot with `HI` runs | The fix is written to `<that directory>/last.json` and to no other path outside it | The cache lives in the directory Android gives as the app's private files directory |

## End-to-end on the device (manual checklist)

Run on the reference device (Android 14) with root. Commands are run from `adb shell` unless they say `su -c`.

| ID | FR | UC | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|
| TC-052 | FR-ONESHOT-001, FR-ONESHOT-002, FR-ONESHOT-008, FR-ONESHOT-018, FR-ONESHOT-019, FR-ONESHOT-020, FR-ONESHOT-023 | UC-ONESHOT-001, UC-ONESHOT-004, UC-ONESHOT-005 step 4 | Locator installed and force-stopped (`am force-stop com.jorge.locator`), location granted, Google Play services present, device outdoors | `su -c am start-foreground-service -n com.jorge.locator/.LocationService`, then `su -c cat /data/data/com.jorge.locator/files/last.json` after the notification goes | A locator notification in Spanish saying it is getting the location appears, and disappears within 30 s; `last.json` is an object with exactly `lat`, `lon`, `acc`, `ts`, `prov`, `prov` one of `gps`, `fused`, `network`, `ts` within the last minute | Locator not open and not opened since the force-stop |
| TC-053 | FR-ONESHOT-003, FR-ONESHOT-004, FR-ONESHOT-019 | UC-ONESHOT-002 | As TC-052, but run TC-052 once outdoors and then move indoors where GPS has no signal | Start the service again and read `last.json` | The notification disappears within 30 s; `last.json` has the five fields, with `prov` `network`, or the earlier fix (same `ts` as in TC-052) if it is at most 2 minutes old | Indoor, no GPS |
| TC-054 | FR-ONESHOT-005, FR-ONESHOT-009, FR-ONESHOT-019, FR-ONESHOT-023 | UC-ONESHOT-003, UC-ONESHOT-005 step 5 | Device location switched off in quick settings | Start the service and time it; read `last.json` | The notification disappears within 30 s (stopwatch); `last.json` is exactly `{"error":"no_fix"}`; no other notification or dialog appears | No position at all |
| TC-055 | FR-ONESHOT-020 | UC-ONESHOT-001 A1, UC-ONESHOT-002 A4 | Play services disabled (`su -c pm disable-user --user 0 com.google.android.gms`; re-enable with `pm enable` afterwards); outdoors | Repeat TC-052 | Same outcome as TC-052, with `prov` `gps` or `network` | Without Google Play services |
| TC-056 | FR-ONESHOT-021, FR-ONESHOT-019 | UC-ONESHOT-001 A2 | As TC-052 | Run the start command twice within 2 s | A single locator notification is visible and it disappears within 30 s of the first start; `last.json` holds one fix | Repeated start during a one-shot |
| TC-057 | FR-ONESHOT-011 | UC-ONESHOT-004 E1 | `last.json` exists after TC-052 | `cat /data/data/com.jorge.locator/files/last.json` without `su`; `su -c ls -l /data/data/com.jorge.locator/files/last.json` | The plain `cat` fails with "Permission denied"; the file's owner is the locator's app user and it has no permission for others | Reading without root |

## Documentation and build (documentation check, build)

| ID | FR | UC | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|
| TC-058 | FR-ONESHOT-017 | UC-ONESHOT-005 step 1 | `apps/locator/README.md` on the branch | A developer reads it | It shows the command `am start-foreground-service -n com.jorge.locator/.LocationService` from a root shell, the 30 s time limit, the fallback order (last known position up to 2 minutes old, then network location), the report without location, the path `/data/data/com.jorge.locator/files/last.json`, an example with the five fields and fake values, and `{ "error": "no_fix" }` | — |
| TC-059 | FR-ONESHOT-023 | UC-ONESHOT-005 steps 4–5 | `apps/locator/README.md` on the branch | A developer reads the manual checklist | It adds the steps of TC-052 and TC-054: start the service from a root shell, see the notification while it runs and see it disappear, read `last.json` with root, with a fix outdoors and `{ "error": "no_fix" }` with device location switched off | — |
| TC-060 | FR-ONESHOT-013, FR-ONESHOT-016, FR-LOCSTATUS-013 | UC-ONESHOT-005 step 2, E1, E2 | The branch, no device or emulator attached | `apps/locator/gradlew -p apps/locator --offline assembleDebug lintDebug testDebugUnitTest` runs | It succeeds and the test report includes TC-013…TC-016 and TC-025…TC-051; the run does not take the 30 s time limit per test; tests and README contain only the fake values listed above (no real coordinates, fingerprints, hostnames, credentials or WiFi names) | No device |

## Coverage

| FR | Cases |
|---|---|
| FR-LOCSTATUS-012 | TC-013, TC-014, TC-015, TC-016, TC-025, TC-028, TC-029 |
| FR-LOCSTATUS-013 | TC-013, TC-016, TC-025, TC-060 |
| FR-ONESHOT-001 | TC-025, TC-027, TC-028, TC-036, TC-037, TC-041, TC-042, TC-052 |
| FR-ONESHOT-002 | TC-025, TC-026, TC-027, TC-052 |
| FR-ONESHOT-003 | TC-028, TC-029, TC-030, TC-031, TC-034, TC-035, TC-036, TC-053 |
| FR-ONESHOT-004 | TC-028, TC-029, TC-030, TC-032, TC-033, TC-034, TC-053 |
| FR-ONESHOT-005 | TC-036, TC-037, TC-054 |
| FR-ONESHOT-006 | TC-025, TC-028, TC-037, TC-038, TC-039 |
| FR-ONESHOT-007 | TC-040 |
| FR-ONESHOT-008 | TC-045, TC-046, TC-051, TC-052 |
| FR-ONESHOT-009 | TC-047, TC-054 |
| FR-ONESHOT-010 | TC-046, TC-047, TC-048, TC-049 |
| FR-ONESHOT-011 | TC-051, TC-057 |
| FR-ONESHOT-012 | TC-049, TC-050 |
| FR-ONESHOT-013 | TC-025, TC-028, TC-029, TC-037, TC-060 |
| FR-ONESHOT-014 | TC-028, TC-029, TC-037 |
| FR-ONESHOT-015 | TC-045, TC-047 |
| FR-ONESHOT-016 | TC-060 |
| FR-ONESHOT-017 | TC-058 |
| FR-ONESHOT-018 | TC-052 |
| FR-ONESHOT-019 | TC-052, TC-053, TC-054, TC-056 |
| FR-ONESHOT-020 | TC-052, TC-055 |
| FR-ONESHOT-021 | TC-043, TC-044, TC-056 |
| FR-ONESHOT-022 | TC-028, TC-029 |
| FR-ONESHOT-023 | TC-052, TC-054, TC-059 |

Flows: UC-ONESHOT-001 (fix in time) end to end by TC-052, TC-055, TC-056 and at JVM level by TC-025–TC-027,
TC-041, TC-043–TC-045, TC-049; UC-ONESHOT-002 (fallback) by TC-053 and TC-028–TC-036, TC-039, TC-042, TC-046;
UC-ONESHOT-003 (no location) by TC-054 and TC-036, TC-037, TC-047, TC-050; UC-ONESHOT-004 (read the cache) by
TC-052, TC-057 and TC-045–TC-048, TC-051; UC-ONESHOT-005 by TC-058–TC-060; UC-LOCSTATUS-002 by TC-013–TC-016 and the
unchanged #25 cases TC-022–TC-024.
