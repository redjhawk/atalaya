# Test cases: issue #27, locator offline queue with batch sending and idempotency

Specifications: `docs/specifications/locator-offline-queue/functional.md`, and
`docs/specifications/locator-status-screen/functional.md` (FR-LOCSTATUS-006, whose "sin datos" for "Último envío al
server" FR-OFFQUEUE-029 replaces). Batch contract: `server/README.md`, "Telemetry intake" (#13, unchanged). Use cases:
UC-OFFQUEUE-001…006, UC-LOCSTATUS-001.

The locator catalogues of #25 and #26 hold TC-001…TC-060. This change redefines TC-006 (section "Existing cases
changed") and adds TC-061 onwards. IDs keep their numbers.

## Levels and boundaries

- **Unit (JVM)**: `apps/locator/app/src/test/`, run by `testDebugUnitTest`, without device, emulator or Robolectric.
  The status screen content is checked through the presenter that builds it (as in #25).
- **Integration (JVM)**: the device id store, the offline queue and the sender run with their real code over a real
  temporary directory (JUnit `TemporaryFolder`) standing for the app's private files directory, and send real HTTP to a
  local test server (OkHttp `MockWebServer`) on loopback, whose URL is the configured device API address. The queue is
  driven through its public entry points (enqueue a report, the network becoming available or lost, the clock reaching
  a retry) and observed through the requests the test server records, the queue's element count, the last confirmed
  batch time, and the files in the temporary directory. "Reopened" means a new instance over the same directory.
- **Boundaries faked in JVM tests** (and only these):
  - the **clock**: the injected clock. "At T0+X" means the test has set the clock (and the test's virtual coroutine time
    with it) to T0+X; nothing sleeps;
  - **connectivity**: a fake that says whether the device has network and signals when it is lost or comes back;
  - the **device name** Android gives;
  - the **HTTP server**: `MockWebServer`, scripted per request with a status and body, a cut connection
    (`DISCONNECT_AFTER_REQUEST`: the server reads the whole request, then closes without answering) or shut down
    (connection refused).
- **End-to-end (manual, on the device)**: the status screen's lifecycle (open, background, foreground), reboots and
  Android file permissions cannot be driven from the JVM. These cases join the manual checklist of
  `apps/locator/README.md`; the verify stage has no surface for them (see `no-feature-path.md`).
- **Documentation check**: README content, checked by reading `apps/locator/README.md` at review.

## Example values (all fake)

- `T0` = 1000000000000 ms: the injected clock at the start of every JVM case. `DAY` = 86400000 ms.
- `R1`: report with fix `{1.234567, 2.345678, 4.5, 999999990000, "gps"}` and sample
  `{1000000000000; 72, false; "mobile", -90}`.
- `R2`: report without fix, sample `{1000000001000; 33, true; "wifi", -60}`.
- `R3`: report with fix `{-1.5, -2.5, 20.0, 1000000002000, "network"}` and sample `{1000000002000; 50, false; "none",
  no signal}`.
- Fix notation: `{lat, lon, acc, ts, prov}`. Sample notation: `{ts; level, charging; type, signal}`.
- Device name `Móvil de Prueba` unless a case says otherwise. `UUID` = the regex
  `[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}`.
- Client ID rule: `^[A-Za-z0-9_-]{1,64}$`. Device id rule: `^[a-z0-9][a-z0-9-]{0,63}$`.
- WiFi name, where a fake can carry one: `EXAMPLE-SSID`.
- **Echo 200**: the test server answers `200` with body `{"fixes":[…],"samples":[…]}` listing every `id` of the request
  it received, as the server contract says. Unless a case says otherwise the server answers echo 200, the device has
  network and the address is configured.
- "Sent IDs" means the `id` values found in the bodies of the requests the test server recorded.

## Existing cases changed (unit, JVM)

FR-OFFQUEUE-029 and FR-OFFQUEUE-030 give the status screen two inputs it did not have.

| ID | FR | UC | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|
| TC-006 | FR-LOCSTATUS-006, FR-LOCSTATUS-009, FR-OFFQUEUE-029, FR-OFFQUEUE-030 | UC-LOCSTATUS-001, UC-OFFQUEUE-005 A1 | Any permission state (run with all granted and with none granted); no confirmed batch; 0 elements in the queue | The screen content is presented | "Último fix: sin datos", "Último envío al server: sin datos", "Conexión de comandos: sin datos" and "Elementos en cola: 0", under the sections of #25 | Placeholders do not depend on permissions; empty queue |

TC-018 (fresh install, nothing sent) and TC-023 (README checklist) of #25 still hold; TC-110 states the checklist step
FR-OFFQUEUE-032 replaces.

## Device id (integration, JVM)

| ID | FR | UC | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|
| TC-061 | FR-OFFQUEUE-023, FR-OFFQUEUE-024, FR-OFFQUEUE-025 | UC-OFFQUEUE-001 step 2 | Empty temporary directory; device name `Móvil de Prueba` | The device id is requested | It matches `^UUID-m-vil-de-prueba$`, is 52 characters long and matches the device id rule | First generation; accented character |
| TC-062 | FR-OFFQUEUE-024, FR-OFFQUEUE-025 | UC-OFFQUEUE-001 A3 | Empty temporary directory per row; device names: `PIXEL 8`; `  --Hola!!  Mundo--  `; `Teléfono 📱 Ana`; empty string; `ñ€@`; 40 × `A`; `abcdefghijklmnopqrstuvwxyz -tail` | The device id is requested | Respectively: `^UUID-pixel-8$`; `^UUID-hola-mundo$`; `^UUID-tel-fono-ana$`; `^UUID$` (36 characters); `^UUID$` (36 characters); `UUID` + `-` + 27 × `a` (64 characters); `^UUID-abcdefghijklmnopqrstuvwxyz$` (63 characters). Every id matches the device id rule and none ends in `-` | Uppercase, repeated and leading/trailing symbols, emoji, empty, nothing valid, too long, cut landing on a dash |
| TC-063 | FR-OFFQUEUE-023 | UC-OFFQUEUE-001 A4 | A device id generated in directory D with name `Móvil de Prueba` | The store is reopened over D with device name `Otro Nombre`, and the id is requested twice | Both reads equal the first id exactly; a second, fresh directory gives an id whose UUID part differs | Restart; device name changed later; repeated read |
| TC-064 | FR-OFFQUEUE-025, FR-OFFQUEUE-028 | UC-OFFQUEUE-001 step 6 | The device id read as in TC-061 | `R1` is enqueued | The single recorded request is `POST /telemetry/<that id>` (path exactly that) | The id is the path segment |

## Queue data and sending with network (integration, JVM)

| ID | FR | UC | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|
| TC-065 | FR-OFFQUEUE-001, FR-OFFQUEUE-009, FR-OFFQUEUE-012, FR-OFFQUEUE-026, FR-OFFQUEUE-029 | UC-OFFQUEUE-001 main flow | Empty queue; no confirmed batch | `R1` is enqueued at T0 | Exactly one request, at T0, whose body has one fix with exactly the keys `id`, `lat`, `lon`, `acc`, `ts`, `prov` and values 1.234567, 2.345678, 4.5, 999999990000, "gps", and one sample with exactly `id`, `ts`, `battery`, `network` and values 1000000000000, `{"level":72,"charging":false}`, `{"type":"mobile","signal":-90}`; afterwards the queue count is 0 and the last confirmed batch time is 1000000000000 | Sent at once, no retry wait |
| TC-066 | FR-OFFQUEUE-001, FR-OFFQUEUE-009 | UC-OFFQUEUE-001 A1 | Empty queue; no address configured | `R2` is enqueued, then the address is configured and `R3` is enqueued | After `R2` the count is 1; the request carries no fix for `R2` and the sample `{ts 1000000001000, battery {33, true}, network {"wifi", -60}}`; `R3`'s sample has `network` `{"type":"none"}` with no `signal` key | Report without fix; sample without signal |
| TC-067 | FR-OFFQUEUE-028, FR-OFFQUEUE-001 | UC-OFFQUEUE-001 A5 | No address configured; network available | `R1` and `R2` are enqueued, the network is lost and comes back, and the clock reaches T0+DAY | The test server records no request; the count is 3 until T0+DAY | No address: nothing is ever attempted |
| TC-068 | FR-OFFQUEUE-001, FR-OFFQUEUE-008 | UC-OFFQUEUE-002 step 1 | No network | `R1` is enqueued | No request; count 2 | Report enters without network |
| TC-069 | FR-OFFQUEUE-002, FR-OFFQUEUE-004 | UC-OFFQUEUE-001 step 3 | No network; empty queue | 1000 reports with fix (distinct `ts`) are enqueued, the queue is reopened, 1000 more are enqueued, then the network comes back | Across all requests: 2000 distinct fix IDs and 2000 distinct sample IDs, each matching the client ID rule | Uniqueness across a restart |
| TC-070 | FR-OFFQUEUE-002 | UC-OFFQUEUE-001 step 3 | No network | Two threads enqueue 100 reports with fix each at the same time; then the network comes back | Count 400 before sending; the requests carry 200 distinct fix IDs and 200 distinct sample IDs | Concurrent enqueue |
| TC-071 | FR-OFFQUEUE-003, FR-OFFQUEUE-004 | UC-OFFQUEUE-003 step 4, UC-OFFQUEUE-005 A4 | Server answers `503` | `R1` and `R2` are enqueued (requests 1 and 2 fail); the queue is reopened with the server now on echo 200, and the network comes back | Count after reopening is 3; the request after reopening carries the same fix and sample IDs and values as the earlier requests | Persistence of contents and IDs (spec item 8) |
| TC-072 | FR-OFFQUEUE-005 | UC-OFFQUEUE-001 step 3 | Temporary directory D given as the app's files directory; no network | `R1` is enqueued and the device id is generated | Every file the locator created is inside D; no file is created elsewhere (the parent of D holds only D) | Private storage lives where Android gives it |
| TC-073 | FR-OFFQUEUE-006 | UC-OFFQUEUE-001 step 3 | Network `wifi`, -60; the network fake carries the WiFi name `EXAMPLE-SSID` | A report is enqueued without network, the queue is reopened, the network comes back | No file in the temporary directory and no request body contains `EXAMPLE-SSID`; the sample's `network` has only `type` and `signal` | Stored and sent forms |

## Network return and batches (integration, JVM)

| ID | FR | UC | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|
| TC-074 | FR-OFFQUEUE-007, FR-OFFQUEUE-008, FR-OFFQUEUE-010 | UC-OFFQUEUE-002 main flow | No network | `R1`, `R2`, `R3` are enqueued (count 5), and the network comes back | No request before the network returns; then one request with fixes in this order `R1`, `R3` (`ts` 999999990000, 1000000002000) and samples `R1`, `R2`, `R3`; count 0 | Accumulated reports sent without anyone asking |
| TC-075 | FR-OFFQUEUE-007, FR-OFFQUEUE-008, FR-OFFQUEUE-013 | UC-OFFQUEUE-002 | Test server shut down; no network | `R1` and `R2` are enqueued; the test server is started again and the network comes back | Count 3 while unreachable; after the return, one request with both reports' items and count 0 | Spec item 1: unreachable server |
| TC-076 | FR-OFFQUEUE-009, FR-OFFQUEUE-010, FR-OFFQUEUE-026 | UC-OFFQUEUE-002 A1 | No network; 1201 reports with fix, report i having fix and sample `ts` T0−1201000+1000·i (i = 0…1200) | The network comes back | Three requests, with 500, 500 and 201 fixes and 500, 500 and 201 samples; request 1 holds the items with i 0…499, request 2 i 500…999, request 3 i 1000…1200; count 0 | Over 500; oldest first; all in one attempt |
| TC-077 | FR-OFFQUEUE-009, FR-OFFQUEUE-010 | UC-OFFQUEUE-002 A1 | No network; 501 reports without fix, sample `ts` ascending | The network comes back | Two requests: 500 samples and no fix, then 1 sample (the newest) and no fix | Samples alone over the limit; no empty batch |
| TC-078 | FR-OFFQUEUE-010, FR-OFFQUEUE-018 | UC-OFFQUEUE-002 A1 | No network; 501 reports with fix, all with fix `ts` 999999990000, enqueued in order A0…A500 | The network comes back | The first request's fixes are those of A0…A499; the second carries only A500's fix | Equal `ts`: order of entry |
| TC-079 | FR-OFFQUEUE-012 | UC-OFFQUEUE-001 A2 | Server answers `R1`'s request with `200` and body listing only `R1`'s fix ID | `R1` is enqueued; then `R2` is enqueued with echo 200 | After the first response the count is 1; the second request carries `R1`'s sample (same ID and values) and `R2`'s sample; count 0 | Partial confirmation |
| TC-080 | FR-OFFQUEUE-026, FR-OFFQUEUE-013 | UC-OFFQUEUE-002 A2 | No network; 600 reports with fix (1200 elements); server answers echo 200, then `503` | The network comes back | Exactly two requests in that attempt; count 200 (the 100 newest reports); a third request comes only at T0+30000 | Attempt stops at the first failing batch |

## Confirmation, loss and `400` (integration, JVM)

| ID | FR | UC | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|
| TC-081 | FR-OFFQUEUE-013, FR-OFFQUEUE-003, FR-OFFQUEUE-029 | UC-OFFQUEUE-001 E2, UC-OFFQUEUE-003 A2 | No confirmed batch; one run per first response: `503`, `401`, `500`, `404`, cut connection, refused connection | `R1` is enqueued at T0; the clock reaches T0+30000 with echo 200 | After the first response: count 2 and last confirmed batch still none; the retry request carries the same fix and sample IDs and values as the first | Every non-200, non-400 outcome |
| TC-082 | FR-OFFQUEUE-014, FR-OFFQUEUE-003, FR-OFFQUEUE-012, FR-OFFQUEUE-029 | UC-OFFQUEUE-003 main flow | Server answers the first request with a cut connection after reading it, then echo 200 | `R1` is enqueued at T0; the clock reaches T0+30000 | The two recorded bodies have identical `fixes` and `samples` (IDs and values); count 0 after the second; last confirmed batch time 1000000030000 | Lost confirmation (spec item 2) |
| TC-083 | FR-OFFQUEUE-015, FR-OFFQUEUE-029 | UC-OFFQUEUE-001 E1 | No confirmed batch; server answers `400` with body `invalid batch: fixes[0].lat` | `R1` is enqueued at T0; then the clock reaches T0+1800000, the network is lost and comes back, and `R2` is enqueued | Count 0 after the `400`; last confirmed batch still none; the only later request carries only `R2`'s sample, no ID of `R1` | Rejected batch never resent |
| TC-084 | FR-OFFQUEUE-015 | UC-OFFQUEUE-003 E1 | No network; 600 reports with fix; server answers `400` to the first request, then echo 200 | The network comes back, and `R2` is enqueued afterwards | No request after the first contains an ID of the first request; the IDs of the 100 newest reports are sent and confirmed; count 0 at the end | The rest of the queue is not affected |
| TC-085 | FR-OFFQUEUE-029, FR-OFFQUEUE-004 | UC-OFFQUEUE-005 A3, A4 | Echo 200 | `R1` is enqueued at T0+5000; the store is reopened; then at T0+60000 `R2` gets `503`, at T0+90000 `400`, and a cut connection after that | Last confirmed batch time is 1000000005000 after the `200`, after reopening, and after each failure | Persists; failures do not change it |

## Retries (integration, JVM)

| ID | FR | UC | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|
| TC-086 | FR-OFFQUEUE-027 | UC-OFFQUEUE-003 A1 | Server answers `503` to every request | `R1` is enqueued at T0 and the clock is moved to 1 ms before and to each expected time | Requests at exactly T0, T0+30000, T0+90000, T0+210000, T0+450000, T0+930000, T0+1830000, T0+2730000; none at 1 ms before each; the test takes no real waiting | 30 s, 1, 2, 4, 8 min, then 15 min repeated |
| TC-087 | FR-OFFQUEUE-027 | UC-OFFQUEUE-003 step 6 | Server answers `503`, `503`, echo 200, then `503` | `R1` is enqueued at T0 (fails), retries at T0+30000 (fails) and T0+90000 (200); `R2` is enqueued at T0+100000 (fails) | The next request is at T0+130000, none between T0+100001 and T0+129999 | A `200` resets the wait |
| TC-088 | FR-OFFQUEUE-026, FR-OFFQUEUE-027 | UC-OFFQUEUE-003 A3 | Server answers `503` twice, then echo 200; next retry due at T0+90000 | `R1` is enqueued at T0 (fails), retry at T0+30000 (fails); `R2` is enqueued at T0+40000 | A request at T0+40000 carrying `R1`'s and `R2`'s items; count 0 | New report does not wait for the retry |
| TC-089 | FR-OFFQUEUE-007, FR-OFFQUEUE-027 | UC-OFFQUEUE-003 A3, A4 | Server answers `503`, then echo 200 | `R1` is enqueued at T0 (fails); the network is lost at T0+10000; the clock reaches T0+30000 and T0+1000000; the network comes back at T0+1000000 | No request between T0+10000 and T0+999999; one request at T0+1000000; count 0 | Retry time without network; network return during the wait |

## Discard (integration, JVM)

| ID | FR | UC | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|
| TC-090 | FR-OFFQUEUE-016, FR-OFFQUEUE-019 | UC-OFFQUEUE-004 | No network; clock at T0 | Three reports are enqueued: X (fix and sample `ts` T0−DAY), Y (`ts` T0−DAY−1), Z (`ts` T0+60000); then the network comes back | Count 4 before sending; one request with fixes and samples of X and Z only; Y's IDs are never sent | Exactly 24 h kept; 24 h + 1 ms discarded; future `ts` kept |
| TC-091 | FR-OFFQUEUE-016, FR-OFFQUEUE-019 | UC-OFFQUEUE-004 | No network; report with fix `ts` T0−10000 and sample `ts` T0 enqueued at T0 | The clock reaches T0+DAY and the network comes back | The request carries the sample only, no fix | Age measured when the batch is built (spec item 5) |
| TC-092 | FR-OFFQUEUE-016, FR-OFFQUEUE-019 | UC-OFFQUEUE-004 | No network; `R1` enqueued at T0 | The clock reaches T0+DAY+1 and `R2` (sample `ts` T0+DAY) is enqueued | Count 1 right after the enqueue; when the network comes back, the request carries only `R2`'s sample | Discard on enqueue |
| TC-093 | FR-OFFQUEUE-011, FR-OFFQUEUE-019 | UC-OFFQUEUE-003 A5 | Server answers `503`, then echo 200 | `R1` is enqueued at T0 (fails); the network is lost; at T0+DAY+10000, `R2` is enqueued (sample `ts` T0+DAY+10000); the network comes back | The request after the return carries `R2`'s sample and no ID of `R1`; when only `R1` is queued, no request is made at all and the count becomes 0 | Item in a failed batch then expired; no empty batch |
| TC-094 | FR-OFFQUEUE-017, FR-OFFQUEUE-018, FR-OFFQUEUE-011 | UC-OFFQUEUE-004 | No network; 2500 reports with fix, report i with fix `ts` T0−5000000+2000·i and sample `ts` that plus 1000 (count 5000) | A new report N with fix (`ts` T0) is enqueued, then the network comes back | Count stays 5000 after the enqueue; the sent IDs include N's fix and sample and exclude report 0's fix and sample; 2500 fixes and 2500 samples are sent in all | Full queue (spec item 4) |
| TC-095 | FR-OFFQUEUE-017 | UC-OFFQUEUE-004 | No network; 4999 elements: one report without fix with the lowest `ts`, then 2499 reports with fix | A new report with fix is enqueued | Count 5000; only the report without fix is discarded (its sample ID is never sent) | One element short of full |
| TC-096 | FR-OFFQUEUE-017 | UC-OFFQUEUE-004 | Full queue as TC-094 | A new report without fix is enqueued | Count 5000; report 0's fix is never sent; report 0's sample is sent | Full plus 1 element |
| TC-097 | FR-OFFQUEUE-018 | UC-OFFQUEUE-004 | Full queue whose two oldest elements are the samples of reports P and Q without fix, both `ts` T0−9000000, P enqueued before Q | A new report without fix is enqueued | P's sample is never sent; Q's sample is sent | Equal `ts` |
| TC-098 | FR-OFFQUEUE-017 | UC-OFFQUEUE-004 | Full queue as TC-094 | A new report with fix whose fix and sample `ts` are T0−6000000 (older than everything queued) is enqueued | Count 5000; both its IDs are sent; report 0's fix and sample are not | The new report always enters |

## Status screen (unit, JVM; integration where noted)

| ID | FR | UC | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|
| TC-099 | FR-OFFQUEUE-029, FR-OFFQUEUE-030 | UC-OFFQUEUE-005 main flow | Time zone `Europe/Madrid`; last confirmed batch 1796152500000; 7 elements | The screen content is presented | It holds "Último envío al server: 01/12/2026 20:15" and "Elementos en cola: 7" | Device time zone, not UTC |
| TC-100 | FR-OFFQUEUE-029 | UC-OFFQUEUE-005 | Locale English; time zone and instant per row: `UTC`, 1796152500000; `UTC`, 1767600420000; `Europe/Madrid`, 1798759800000 | The screen content is presented | "Último envío al server: " followed by `01/12/2026 19:15`; `05/01/2026 08:07`; `01/01/2027 00:30` | Zero padding; date crossing a year in local time; non-Spanish locale |
| TC-101 | FR-OFFQUEUE-029, FR-OFFQUEUE-030, FR-OFFQUEUE-031 | UC-OFFQUEUE-005 A2 (integration) | Real queue and store over a temporary directory, echo 200 | Content is presented, `R1` is enqueued at T0+60000 (time zone `UTC`), and content is presented again | First: "sin datos" and "Elementos en cola: 0"; second: "Último envío al server: 09/09/2001 01:47" and "Elementos en cola: 0"; with no network instead, second shows "sin datos" and "Elementos en cola: 2" | Values read at presentation time |

## End-to-end on the device (manual checklist)

Run on the reference device (Android 14) with root, with no device API address configured (#28, #29 not deployed).

| ID | FR | UC | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|
| TC-102 | FR-OFFQUEUE-001, FR-OFFQUEUE-028, FR-OFFQUEUE-029, FR-OFFQUEUE-030, FR-OFFQUEUE-032 | UC-OFFQUEUE-005 A1, UC-OFFQUEUE-001 A5 | Fresh install, location granted, outdoors | Open the locator; leave it; run `su -c am start-foreground-service -n com.jorge.locator/.LocationService`; wait for the notification to go; open the locator; switch device location off and repeat | "Último envío al server: sin datos" and "Elementos en cola: 0" at first; then "Elementos en cola: 2"; then 3; "sin datos" stays | Device without address: nothing sent |
| TC-103 | FR-OFFQUEUE-031 | UC-OFFQUEUE-005 step 4 | Locator open in foreground showing "Elementos en cola: N" | Run the one-shot from `adb shell` with the screen visible; then leave and return | The value stays N while visible and is N+2 (or N+1 without fix) after returning; the screen offers no control to send or empty the queue | No live update; read-only |
| TC-104 | FR-OFFQUEUE-004 | UC-OFFQUEUE-005 A4 | "Elementos en cola: N" with N > 0 | `am force-stop com.jorge.locator`, open; then reboot the device, open | "Elementos en cola: N" both times | Killed by the system; reboot |
| TC-105 | FR-OFFQUEUE-005 | UC-OFFQUEUE-001 step 3 | After TC-102 | `ls -lR /data/data/com.jorge.locator/files` without `su`; `su -c ls -lR /data/data/com.jorge.locator/files` | Without root: "Permission denied"; with root: the queue and device id files are owned by the locator's app user and grant nothing to others | Reading without root |

## Documentation and build (documentation check, build)

| ID | FR | UC | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|
| TC-106 | FR-OFFQUEUE-022 | UC-OFFQUEUE-006 step 1 | `apps/locator/README.md` on the branch | A developer reads it | It describes: what enters the queue (fix and sample of each one-shot report); that it is persistent and private; sending on a new report, on network return and on retries of 30 s, 1, 2, 4, 8 and 15 min; deletion only after a `200` that lists the ID; resending with the same client IDs; deletion of a `400` batch; discard over 24 h and over 5000 elements, oldest first; the device id `<uuid>-<name>` (form, private storage, never changes); and that nothing is sent on the device without certificate and device API address (#28, #29) | — |
| TC-107 | FR-OFFQUEUE-032 | UC-OFFQUEUE-006 step 4 | `apps/locator/README.md` on the branch | A developer reads the manual checklist | The "sin datos" step for "Último envío al server" now reads that it shows "sin datos" while the locator has sent nothing, and that "Elementos en cola" grows by 2 after a one-shot with fix (1 without fix); it includes TC-102…TC-105 | Replaces that step of #25's TC-023 |
| TC-108 | FR-OFFQUEUE-020, FR-OFFQUEUE-021 | UC-OFFQUEUE-006 steps 2–3, E1, E2 | The branch, no device or emulator attached | `apps/locator/gradlew -p apps/locator --offline assembleDebug lintDebug testDebugUnitTest` runs | It succeeds; the report includes TC-006 and TC-061…TC-101, which cover the 11 subjects of FR-OFFQUEUE-020 (no network TC-074/TC-075, lost confirmation TC-082, deletion only after confirmation TC-079/TC-081, full queue TC-094, over 24 h TC-090/TC-091, batches TC-076, `400` TC-083, persistence TC-071, retries TC-086/TC-087/TC-088, device id TC-061–TC-064, status screen TC-099–TC-101); TC-086 finishes in under 5 s of real time; tests and README hold only the fake values above (no real coordinates, fingerprints, hostnames or credentials) | No device; no real waiting |

## Coverage

| FR | Cases |
|---|---|
| FR-OFFQUEUE-001 | TC-065, TC-066, TC-067, TC-068, TC-102 |
| FR-OFFQUEUE-002 | TC-069, TC-070 |
| FR-OFFQUEUE-003 | TC-071, TC-081, TC-082 |
| FR-OFFQUEUE-004 | TC-069, TC-071, TC-085, TC-104 |
| FR-OFFQUEUE-005 | TC-072, TC-105 |
| FR-OFFQUEUE-006 | TC-073 |
| FR-OFFQUEUE-007 | TC-074, TC-075, TC-089 |
| FR-OFFQUEUE-008 | TC-068, TC-074, TC-075 |
| FR-OFFQUEUE-009 | TC-065, TC-066, TC-076, TC-077 |
| FR-OFFQUEUE-010 | TC-074, TC-076, TC-077, TC-078 |
| FR-OFFQUEUE-011 | TC-093, TC-094 |
| FR-OFFQUEUE-012 | TC-065, TC-079, TC-082 |
| FR-OFFQUEUE-013 | TC-075, TC-080, TC-081 |
| FR-OFFQUEUE-014 | TC-082 |
| FR-OFFQUEUE-015 | TC-083, TC-084 |
| FR-OFFQUEUE-016 | TC-090, TC-091, TC-092 |
| FR-OFFQUEUE-017 | TC-094, TC-095, TC-096, TC-098 |
| FR-OFFQUEUE-018 | TC-078, TC-094, TC-097 |
| FR-OFFQUEUE-019 | TC-090, TC-091, TC-092, TC-093 |
| FR-OFFQUEUE-020 | TC-108 |
| FR-OFFQUEUE-021 | TC-108 |
| FR-OFFQUEUE-022 | TC-106 |
| FR-OFFQUEUE-023 | TC-061, TC-063 |
| FR-OFFQUEUE-024 | TC-061, TC-062 |
| FR-OFFQUEUE-025 | TC-061, TC-062, TC-064 |
| FR-OFFQUEUE-026 | TC-065, TC-076, TC-080, TC-088 |
| FR-OFFQUEUE-027 | TC-086, TC-087, TC-088, TC-089 |
| FR-OFFQUEUE-028 | TC-064, TC-067, TC-102 |
| FR-OFFQUEUE-029 | TC-006, TC-065, TC-081, TC-082, TC-083, TC-085, TC-099, TC-100, TC-101, TC-102 |
| FR-OFFQUEUE-030 | TC-006, TC-099, TC-101, TC-102 |
| FR-OFFQUEUE-031 | TC-101, TC-103 |
| FR-OFFQUEUE-032 | TC-102, TC-107 |
| FR-LOCSTATUS-006 | TC-006, TC-018 |

Flows: UC-OFFQUEUE-001 (enqueue and send with network) at integration level by TC-061–TC-073 and TC-079, TC-083;
UC-OFFQUEUE-002 (send on network return) by TC-074–TC-078, TC-080; UC-OFFQUEUE-003 (retry and resend) by TC-081,
TC-082, TC-084, TC-086–TC-089, TC-093; UC-OFFQUEUE-004 (discard) by TC-090–TC-098; UC-OFFQUEUE-005 (status screen) by
TC-099–TC-101 and end to end by TC-102–TC-104; UC-OFFQUEUE-006 by TC-106–TC-108.
