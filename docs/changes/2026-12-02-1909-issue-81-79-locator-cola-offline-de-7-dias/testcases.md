# Test cases: issue #81, locator offline queue expiry of 7 days

Specification: `docs/specifications/locator-offline-queue/functional.md` (FR-OFFQUEUE-016 redefined to 7 days,
FR-OFFQUEUE-019, FR-OFFQUEUE-020 item 5, FR-OFFQUEUE-022 and the new FR-OFFQUEUE-033). Use cases: UC-OFFQUEUE-002 (A2,
A3), UC-OFFQUEUE-003 A5, UC-OFFQUEUE-004, UC-OFFQUEUE-006.

The catalogue of #27 (`docs/changes/2026-12-01-2012-issue-27-1-locator-cola-offline-con-envio-por-lo/testcases.md`)
holds TC-061…TC-108 for the offline queue. This change redefines the cases that encoded the 24-hour limit (TC-090,
TC-091, TC-092, TC-093, TC-106, TC-108) and adds TC-124 onwards. IDs keep their numbers. Every other case of #27 still
holds unchanged: none depends on the expiry (TC-067 only needs nothing to be sent until T0+DAY; TC-094…TC-098 use
`ts` within 2 hours of T0).

## Levels and boundaries

As in #27: integration (JVM) runs the real queue and sender over a JUnit `TemporaryFolder` and sends real HTTP to an
OkHttp `MockWebServer`; only the clock, connectivity, the device name and the HTTP server are faked. "At T0+X" means
the injected clock (and virtual coroutine time) is set to T0+X; nothing sleeps. Documentation cases are checked by
reading the files at review.

There is no end-to-end case: the issue's feature path (airplane mode, then the point reaches the server) needs the
device, a certificate and a device API address (#28, #29); see `no-feature-path.md`.

## Example values (all fake)

- `T0` = 1000000000000 ms, the injected clock at the start of every case. `H` = 3600000 ms (1 hour).
  `DAY` = 86400000 ms. `WEEK` = 604800000 ms (168 hours).
- `R1`: report with fix `{1.234567, 2.345678, 4.5, 999999990000, "gps"}` (fix `ts` = T0−10000) and sample
  `{1000000000000; 72, false; "mobile", -90}`.
- `report(ts)`: a report with fix and sample, both with that `ts`; `report(ts, no fix)`: sample only.
- Unless a case says otherwise the test server answers echo 200 (lists every received `id`), and the address is
  configured. "Sent `ts`" means the `ts` values in the bodies the test server recorded.

## Existing cases changed (integration, JVM)

| ID | FR | UC | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|
| TC-090 | FR-OFFQUEUE-016, FR-OFFQUEUE-019 | UC-OFFQUEUE-004 step 2, UC-OFFQUEUE-002 A3 | No network; clock at T0 | Three reports are enqueued: X = `report(T0−WEEK)` (`ts` 999395200000), Y = `report(T0−WEEK−1)` (`ts` 999395199999), Z = `report(T0+60000)`; then the network comes back | Count 4 right after the enqueues; one request whose fix `ts` are exactly [999395200000, 1000000060000] and sample `ts` exactly [999395200000, 1000000060000]; Y's IDs are never sent | Exactly 168 h kept; 168 h + 1 ms discarded on enqueue; future `ts` kept |
| TC-091 | FR-OFFQUEUE-016, FR-OFFQUEUE-019 | UC-OFFQUEUE-002 step 4, UC-OFFQUEUE-004 A1 | No network; `R1` enqueued at T0 | The clock reaches T0+WEEK (1000604800000) and the network comes back | One request with no fix and one sample with `ts` 1000000000000; count 0 afterwards | Age measured when the batch is built: fix 168 h + 10 s old is dropped, sample exactly 168 h old is sent |
| TC-092 | FR-OFFQUEUE-016, FR-OFFQUEUE-019 | UC-OFFQUEUE-004 step 2 | No network; `R1` enqueued at T0 | The clock reaches T0+WEEK+1 and `report(T0+WEEK, no fix)` is enqueued; then the network comes back | Count 1 right after the enqueue; the only request carries no fix and one sample with `ts` 1000604800000 | Discard on enqueue, 1 ms past the limit |
| TC-093 | FR-OFFQUEUE-011, FR-OFFQUEUE-019 | UC-OFFQUEUE-003 A5 | Server answers `503`, then echo 200 | `R1` is enqueued at T0 (fails); the network is lost; at T0+WEEK+10000 `report(T0+WEEK+10000, no fix)` is enqueued; the network comes back | The request after the return carries one sample with `ts` 1000604810000, no fix and no ID of the failed request; when only `R1` is queued (no second enqueue), no request follows the return and the count becomes 0 | Item of a failed batch expires during the wait; no empty batch |

## Multi-day trip without network (integration, JVM)

| ID | FR | UC | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|
| TC-124 | FR-OFFQUEUE-016, FR-OFFQUEUE-008, FR-OFFQUEUE-010 | UC-OFFQUEUE-002 A2 | No network; clock at T0 | Three reports are enqueued: `report(T0−167·H)`, `report(T0−6·DAY)`, `report(T0−25·H)`; then the network comes back | Count 6 right after the enqueues; one request whose fix `ts` are exactly [999398800000, 999481600000, 999910000000] (oldest first) and sample `ts` the same; count 0 afterwards | 167 h, 6 days and 25 h: none is discarded; what the 24-hour limit dropped before is now sent |
| TC-125 | FR-OFFQUEUE-016, FR-OFFQUEUE-019 | UC-OFFQUEUE-002 A2, A3, UC-OFFQUEUE-004 | No network; `report(T0)` enqueued at T0; one run per row | The clock reaches, per row, T0+167·H (1000601200000), T0+168·H (1000604800000) or T0+169·H (1000608400000), and the network comes back | 167 h and 168 h: one request with fix `ts` [1000000000000] and sample `ts` [1000000000000], count 0. 169 h: no request is recorded and the count is 0 | Issue acceptance examples, element enqueued and left waiting; boundary row |

## Documentation and build (documentation check, build)

| ID | FR | UC | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|
| TC-106 | FR-OFFQUEUE-022 | UC-OFFQUEUE-006 step 1 | `apps/locator/README.md` on the branch | A developer reads it | It describes everything TC-106 of #27 lists, with the discard "over 7 days" (not 24 h) and over 5000 elements, oldest first | Redefined: 7 days |
| TC-126 | FR-OFFQUEUE-033 | UC-OFFQUEUE-006 step 1 | `apps/locator/README.md` and `docs/OPERATIONS.md` on the branch | A reader searches both for the offline queue expiry | Both say that what is not sent expires in the queue after 7 days (`docs/OPERATIONS.md` reads «Lo que no se envía en 7 días caduca en la cola»); neither file states 24 hours (`24 h`, `24 horas`, `24 hours`) as the offline queue's expiry | Old wording left in one of the two files |
| TC-108 | FR-OFFQUEUE-020, FR-OFFQUEUE-021 | UC-OFFQUEUE-006 steps 2–3 | The branch, no device or emulator attached | `apps/locator/gradlew -p apps/locator --offline assembleDebug lintDebug testDebugUnitTest` runs | It succeeds; the report includes TC-006, TC-061…TC-101, TC-124 and TC-125; item 5 of FR-OFFQUEUE-020 ("cola de más de 7 días") is covered by TC-090, TC-091, TC-124 and TC-125 (169 h discarded, 167 h and 168 h sent, between 24 h and 7 days kept); the other items as in #27; tests hold only fake values | Redefined: 7 days; no real waiting |

## Coverage

| FR | Cases |
|---|---|
| FR-OFFQUEUE-016 | TC-090, TC-091, TC-092, TC-124, TC-125 |
| FR-OFFQUEUE-019 | TC-090, TC-091, TC-092, TC-093, TC-125 |
| FR-OFFQUEUE-011 | TC-093 |
| FR-OFFQUEUE-020 | TC-108 |
| FR-OFFQUEUE-022 | TC-106 |
| FR-OFFQUEUE-033 | TC-126 |

Flows: UC-OFFQUEUE-002 A2 (multi-day trip, everything sent) at integration level by TC-124 and TC-125; UC-OFFQUEUE-002
A3 and UC-OFFQUEUE-004 (over 7 days discarded) by TC-090, TC-092 and TC-125; UC-OFFQUEUE-003 A5 by TC-093;
UC-OFFQUEUE-006 by TC-106, TC-108 and TC-126.
