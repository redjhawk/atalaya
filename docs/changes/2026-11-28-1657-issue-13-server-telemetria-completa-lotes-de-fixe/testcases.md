# Test cases: issue #13, telemetry batches with idempotency

Specifications: `docs/specifications/telemetry-batch/functional.md`,
`docs/specifications/telemetry-intake/functional.md`. Use cases: `docs/use-cases/telemetry-batch/`
(UC-TELEMETRY-BATCH-001…003) and, from #12, `docs/use-cases/telemetry-intake/` (UC-TELEMETRY-001,
UC-TELEMETRY-002).

The #12 catalogue (`docs/changes/2026-11-28-1237-issue-12-server-alta-de-device-por-cli-y-primer-f/testcases.md`)
holds TC-001…TC-041. This change redefines some of them (section "Existing cases changed") and adds
TC-042 onwards. IDs keep their numbers.

## Conventions

- **Example values** (fake, never real): fingerprints, device ids and name as in #12 (`FP_A` = 64 × `a`,
  `FP_B`, `FP_C`, `FP_F` never enrolled, `FP_A_UPPER`; `phone-1`, `phone-2`, `phone-3`, `phone-9` never
  enrolled; `Móvil de ejemplo`).
- **Fixes and samples** used below:
  - `F1` = `{"id":"fix-0001","lat":40.0,"lon":-3.0,"acc":12.5,"ts":1700000000000,"prov":"fused"}`
  - `F2` = `{"id":"fix-0002","lat":10.5,"lon":20.25,"acc":3.0,"ts":1700000001000,"prov":"gps"}`
  - `S1` = `{"id":"s-1","ts":1700000000000,"battery":{"level":72,"charging":false},"network":{"type":"mobile","signal":-90}}`
- **Bodies**:
  - `VALID` = `{"fixes":[F1]}`. It replaces the #12 `VALID` (`{"location":{...}}`), which this change
    rejects. Its success response is `{"fixes":["fix-0001"],"samples":[]}`.
  - `VALID_2` = `{"fixes":[F2]}`.
  - `BATCH_3_2`: fixes, in this order, `fix-c` (`lat` 10.5, `lon` 20.25, `acc` 3.0, `ts` 1700000001000,
    `gps`), `fix-a` (`lat` -33.5, `lon` 151.0, `acc` 0, `ts` 1700000002000, `network`), `fix-b`
    (`lat` 40.0, `lon` -3.0, `acc` 12.5, `ts` 1700000003000, `fused`); samples, in this order, `s-2`
    (`ts` 1700000004000, battery 100 charging `true`, network `wifi` signal -60) and `s-1`
    (`ts` 1700000005000, battery 0 charging `false`, network `none` without `signal`). The ids are
    deliberately not sorted. Expected response `R_3_2` =
    `{"fixes":["fix-c","fix-a","fix-b"],"samples":["s-2","s-1"]}`.
- **Requests** carry `content-type: application/json` and the default fingerprint header
  `x-client-cert-sha256`, unless a case says otherwise.
- **Success response**: status `200`, `content-type` starting with `application/json`, body compared as
  JSON with the literal given; "byte-identical" compares the raw bodies of two responses.
- **Rejection message** (`400`): a text body. A problem in a fix or a sample is named by its path, with a
  zero-based position: `fixes[1].lat`, `samples[0].network.signal`, `samples[0].battery.level`,
  `fixes[1].id`. A non-JSON body gets a message containing `JSON`; an oversized body, a message
  containing `1 MiB`.
- **Levels**: *integration (HTTP)*, *integration (CLI)* and *end-to-end* as in #12: the real routers in
  process on a temporary migrated SQLite file with devices enrolled by the CLI binary, or the server
  binary and requests over real TCP.
- **Reading state**: there is no read interface for fixes, samples or last contact (excluded by the
  spec), so they are read from the temporary database file, as in #12: per device, its fixes (`id`,
  `lat`, `lon`, `acc`, `ts`, `prov`, reception time), its samples (`id`, `ts`, battery level, charging,
  network type, signal or none, reception time) and its last contact. Time windows: `t0` just before
  sending, `t1` just after the response, Unix ms; expected `t0 <= value <= t1`.
- **"Nothing stored"**: the device's fixes and samples are the same set as before the request (same ids,
  values and reception times) and its last contact is unchanged.
- **Storage fault** (TC-062 only): the test adds to the temporary database a SQLite trigger on the table
  that stores fixes that aborts the insertion of a fix with `lat` 10.5, and drops it afterwards. This is
  a fault injected at the database boundary, not a mock of server code.

## Existing cases changed

Every #12 case that expects `201` for an accepted `VALID` now expects `200` (FR-TELEMETRY-001), with
`VALID` as defined above; nothing else in them changes: TC-002, TC-009, TC-010, TC-011, TC-012, TC-014,
TC-015, TC-017, TC-018, TC-019, TC-020, TC-025, TC-032, TC-033, TC-038. The cases below change more than that
and replace their #12 rows.

| ID | FR | UC | Level | Given | When | Then | Corner cases |
| --- | --- | --- | --- | --- | --- | --- | --- |
| TC-027 | FR-TELEMETRY-001, FR-TELEMETRY-002, FR-TELEMETRY-BATCH-001, FR-TELEMETRY-BATCH-002 | UC-TELEMETRY-BATCH-001 A1 | integration (HTTP) | `phone-1` enrolled with `FP_A`, `phone-2` with `FP_B`, neither with fixes. | `POST /telemetry/phone-1` with `FP_A` and `VALID`, between `t0` and `t1`. | `200`, body `{"fixes":["fix-0001"],"samples":[]}`; `phone-1` has one fix `fix-0001` with `lat` 40.0, `lon` -3.0, `acc` 12.5, `ts` 1700000000000, `prov` `fused`, reception time in `[t0, t1]`, and no samples; last contact in `[t0, t1]`; `phone-2` has no fixes, no samples, no last contact. | Absent `samples` answered as `[]`. |
| TC-028 | FR-TELEMETRY-BATCH-001 | UC-TELEMETRY-BATCH-001 | integration (HTTP) | `phone-1` enrolled with `FP_A`. | One batch with four fixes: `b-1` (`lat` -90, `lon` -180, `acc` 0, `ts` 1, `gps`), `b-2` (`lat` 90, `lon` 180, `acc` 0.0, `ts` 1700000000000, `network`), `b-3` (`lat` 0, `lon` 0, `acc` 5, `ts` 1700000000001, `fused`), `b-4` (`lat` 40, `lon` -3 as integers, `acc` 12.5, `ts` 1700000000000, `fused`). | `200`, body `{"fixes":["b-1","b-2","b-3","b-4"],"samples":[]}`; four fixes stored; `b-1` has `lon` -180, `acc` 0, `ts` 1, `prov` `gps`. | Inclusive bounds, `acc` 0, smallest `ts`, integers for numbers, every `prov`. |
| TC-029 | FR-TELEMETRY-BATCH-001, FR-TELEMETRY-BATCH-015 | UC-TELEMETRY-BATCH-001 A5 | integration (HTTP) | `phone-1` enrolled with `FP_A`. | A batch with `F1` plus `"alt":650,"speed":"x"`, `S1` with `"network":{"type":"wifi","signal":-60,"ssid":"EjemploWifi"}` and `"screen":"on"`, and top-level `"location":{"lat":1}`, `"wifi_scan":[1,2]`. | `200`, body `{"fixes":["fix-0001"],"samples":["s-1"]}`; one fix with `lat` 40.0 and one sample with network `wifi` and signal -60; neither the database file nor its WAL file contains the bytes `EjemploWifi`. | Unknown fields at every level ignored, SSID not stored, `location` next to `fixes` ignored. |
| TC-030 | FR-TELEMETRY-001, FR-TELEMETRY-002, FR-TELEMETRY-BATCH-003, FR-TELEMETRY-BATCH-012 | UC-TELEMETRY-BATCH-002 | integration (HTTP) | `phone-1` enrolled with `FP_A`; `BATCH_3_2` accepted with response body `B1`; last contact `L1`. | The identical `BATCH_3_2`, sent at least 5 ms after `L1`, between `t0` and `t1`. | `200`; body byte-identical to `B1` and equal to `R_3_2`; `phone-1` still has exactly 3 fixes and 2 samples, each with reception time `L1`; last contact in `[t0, t1]` and greater than `L1`. | Repeated action; full resend moves the last contact. Replaces the #12 "repeated fix is stored again". |
| TC-031 | FR-TELEMETRY-BATCH-001 | UC-TELEMETRY-BATCH-001 | integration (HTTP) | `phone-1` enrolled with `FP_A`. | 10 batches sent concurrently, each with one fix of a distinct id `c-0`…`c-9`. | All `200`, each body naming its own id; `phone-1` has exactly 10 fixes, ids `c-0`…`c-9`. | Concurrency, distinct ids. |
| TC-035 | FR-TELEMETRY-004, FR-TELEMETRY-BATCH-009 | UC-TELEMETRY-BATCH-001 E1 | integration (HTTP) | `phone-1` enrolled with `FP_A`. | Without header: `not json`; `{}`; a valid batch padded to 1 048 577 bytes; `{"fixes":[F1,F1]}`. With `FP_F`: `not json`. To `phone-9` with `FP_A`: `{}`. | All get `401` with a body byte-identical to the `401` of `VALID` without header; no fixes or samples stored anywhere. | Identity before body, before size limit and before duplicate check. |
| TC-036 | FR-TELEMETRY-005, FR-TELEMETRY-006, FR-TELEMETRY-BATCH-007, FR-TELEMETRY-BATCH-008 | UC-TELEMETRY-BATCH-001 E2 | integration (HTTP) | `phone-1` enrolled with `FP_A`; `VALID` accepted; last contact `L1`. | Batches `{"fixes":[F2', F1']}` where `F2'` is `F2` and `F1'` is `F1` with `id` `fix-new` and one change: `lat` 91; `lat` -90.5; `lat` `"40.0"`; `lon` 181; `lon` -181; `acc` -1; `ts` 0; `ts` -5; `ts` 1.5; `ts` `"1700000000000"`; `prov` `wifi`; `prov` `GPS`; `prov` `""`; and without each of `id`, `lat`, `lon`, `acc`, `ts`, `prov`. | Each gets `400` and a message containing `fixes[1].<field>` for the changed or missing field; `phone-1` still has only `fix-0001` (no `fix-0002`); last contact `L1`. | Each bound, wrong types, each missing field, `prov` case, problem at position 1 with a valid fix before it. |
| TC-037 | FR-TELEMETRY-008, FR-TELEMETRY-006, FR-TELEMETRY-BATCH-010 | UC-TELEMETRY-BATCH-001 E5 | integration (HTTP) | `phone-1` enrolled with `FP_A`, nothing stored, no last contact. | On the panel router: `POST /telemetry/phone-1` with `FP_A` and `BATCH_3_2`; without header; with `FP_A` and `not json`. | All `404`; `phone-1` has no fixes, no samples and no last contact. | With and without header, invalid body. |
| TC-039 | FR-TELEMETRY-007 | UC-TELEMETRY-BATCH-001 E1 | end-to-end | A running server; `phone-1` enrolled with `FP_A`; `VALID` accepted over TCP. | The CLI runs `device set-fingerprint phone-1 FP_B`; then `VALID_2` with `FP_B`, then `VALID_2` with `FP_A`. | CLI exits 0; `FP_B` gets `200`, `FP_A` gets `401`; `phone-1` has fixes `fix-0001` and `fix-0002`. | Replacement without restart. |
| TC-040 | FR-TELEMETRY-007 | UC-TELEMETRY-BATCH-001 E1 | end-to-end | A running server; `phone-1` enrolled with `FP_A`; `VALID` accepted over TCP; last contact `L1`. | `device revoke phone-1`; `VALID_2` with `FP_A`; then `device set-fingerprint phone-1 FP_B` and `VALID_2` with `FP_B`. | The `FP_A` request gets `401`, `phone-1` keeps only `fix-0001` and last contact `L1`; the `FP_B` request gets `200` and `phone-1` has `fix-0001` and `fix-0002`. | Revocation without restart. |
| TC-041 | FR-TELEMETRY-008, FR-TELEMETRY-BATCH-010 | UC-TELEMETRY-BATCH-001 E5 | end-to-end | A running server; `phone-1` enrolled with `FP_A`. | `POST /telemetry/phone-1` with `FP_A` and `BATCH_3_2` over TCP to the panel listener. | Status line `HTTP/1.1 404 Not Found`; `phone-1` has no fixes, no samples, no last contact. | Real panel listener. |

## Accepted batches

| ID | FR | UC | Level | Given | When | Then | Corner cases |
| --- | --- | --- | --- | --- | --- | --- | --- |
| TC-042 | FR-TELEMETRY-BATCH-001, FR-TELEMETRY-BATCH-002, FR-TELEMETRY-BATCH-012, FR-TELEMETRY-001, FR-TELEMETRY-002 | UC-TELEMETRY-BATCH-001 | integration (HTTP) | `phone-1` enrolled with `FP_A`, `phone-2` with `FP_B`, nothing stored. | `BATCH_3_2` to `phone-1` with `FP_A`, between `t0` and `t1`. | `200`, `content-type` `application/json`, body `R_3_2`; `phone-1` has exactly the 3 fixes and 2 samples of `BATCH_3_2` with their values (`s-1`: level 0, charging `false`, type `none`, no signal; `s-2`: level 100, charging `true`, `wifi`, -60); every reception time equals `phone-1`'s last contact, which is in `[t0, t1]`; `phone-2` has nothing and no last contact. | Unsorted ids keep their order; battery 0 and 100; `none` without signal. |
| TC-043 | FR-TELEMETRY-BATCH-001, FR-TELEMETRY-BATCH-002 | UC-TELEMETRY-BATCH-001 A1 | integration (HTTP) | `phone-1` enrolled with `FP_A`. | `{"samples":[S1]}`; then `{"fixes":[F2],"samples":[]}`. | First: `200`, body `{"fixes":[],"samples":["s-1"]}`. Second: `200`, body `{"fixes":["fix-0002"],"samples":[]}`. `phone-1` has one fix `fix-0002` and one sample `s-1` (level 72, `mobile`, -90). | Absent list and empty list. |
| TC-044 | FR-TELEMETRY-BATCH-001 | UC-TELEMETRY-BATCH-001 | integration (HTTP) | `phone-1` enrolled with `FP_A`. | One batch of samples `m-1`…`m-6`: `wifi` signal -150; `mobile` signal 0; `wifi` without signal; `mobile` without signal; `none` without signal; battery 50 charging `true`. | `200`, body `{"fixes":[],"samples":["m-1","m-2","m-3","m-4","m-5","m-6"]}`; six samples stored; `m-1` signal -150, `m-2` signal 0, `m-3`, `m-4` and `m-5` have no signal. | Signal bounds, optional signal per type. |
| TC-045 | FR-TELEMETRY-BATCH-001, FR-TELEMETRY-BATCH-002 | UC-TELEMETRY-BATCH-001 A4 | integration (HTTP) | `phone-1` enrolled with `FP_A`. | One batch with 500 fixes `f-000`…`f-499` and 500 samples `s-000`…`s-499`. | `200`; body lists `f-000`…`f-499` and `s-000`…`s-499` in that order; 500 fixes and 500 samples stored. | Both lists at the limit. |
| TC-046 | FR-TELEMETRY-BATCH-006 | UC-TELEMETRY-BATCH-001 A2 | integration (HTTP) | `phone-1` with `FP_A`, `phone-2` with `FP_B`. | `phone-1`: fixes `[{"id":"dup-1","lat":10.5,…}]`, samples `[{"id":"dup-1",…}]`. Then `phone-2`: fixes `[{"id":"dup-1","lat":20.25,…}]`. | Both `200`: `{"fixes":["dup-1"],"samples":["dup-1"]}` and `{"fixes":["dup-1"],"samples":[]}`; `phone-1` has one fix `lat` 10.5 and one sample; `phone-2` has one fix `lat` 20.25. | Same id across lists and across devices. |
| TC-047 | FR-TELEMETRY-BATCH-013 | UC-TELEMETRY-BATCH-001 A3 | integration (HTTP) | `phone-1` enrolled with `FP_A`. | Fixes `fix-a` and `FIX-A`, samples `s-a` and `S-A` in one batch; then a batch with fix `Fix-A`. | Both `200` (`{"fixes":["fix-a","FIX-A"],"samples":["s-a","S-A"]}`, then `{"fixes":["Fix-A"],"samples":[]}`); `phone-1` has 3 fixes and 2 samples. | Case-only differences are neither duplicates in a list nor resends. |
| TC-048 | FR-TELEMETRY-BATCH-007 | UC-TELEMETRY-BATCH-001 | integration (HTTP) | `phone-1` enrolled with `FP_A`. | One batch of fixes with ids `a`, `_`, `-`, `A_b-9`, 64 × `z`. | `200` with those five ids in order; five fixes stored. | Id length 1 and 64, every allowed character class. |

## Resends and idempotency

TC-030 (existing, redefined) is the full identical resend.

| ID | FR | UC | Level | Given | When | Then | Corner cases |
| --- | --- | --- | --- | --- | --- | --- | --- |
| TC-049 | FR-TELEMETRY-BATCH-004, FR-TELEMETRY-BATCH-002 | UC-TELEMETRY-BATCH-002 A1 | integration (HTTP) | `phone-1` enrolled with `FP_A`; `BATCH_3_2` accepted, last contact `L1`. | Fixes `fix-a`, `fix-new` (`lat` 1.5), `fix-c`; samples `s-1`; at least 5 ms after `L1`, between `t0` and `t1`. | `200`, body `{"fixes":["fix-a","fix-new","fix-c"],"samples":["s-1"]}`; `phone-1` has 4 fixes and 2 samples; `fix-new` has `lat` 1.5 and reception time in `[t0, t1]`; `fix-a` keeps reception time `L1`. | Known ids answered in place, mixed with new. |
| TC-050 | FR-TELEMETRY-BATCH-005, FR-TELEMETRY-BATCH-007 | UC-TELEMETRY-BATCH-002 A2 | integration (HTTP) | `phone-1` enrolled with `FP_A`; `{"fixes":[F1],"samples":[S1]}` accepted, reception time `L1`. | The same ids with `F1` `lat` 41.5 and `S1` battery level 10; then `F1` with `lat` 91. | First: `200`, body `{"fixes":["fix-0001"],"samples":["s-1"]}`; `fix-0001` still has `lat` 40.0 and reception time `L1`, `s-1` still level 72. Second: `400` naming `fixes[0].lat`. | Known id with other values; known id with an invalid value is still validated. |
| TC-051 | FR-TELEMETRY-BATCH-014 | UC-TELEMETRY-BATCH-002 A3 | integration (HTTP) | `phone-1` enrolled with `FP_A`; `BATCH_3_2` accepted. | CLI `device set-fingerprint phone-1 FP_B`; `BATCH_3_2` again with `FP_B`. | `200`, body `R_3_2`; `phone-1` still has 3 fixes and 2 samples. | Fingerprint replaced. |
| TC-052 | FR-TELEMETRY-BATCH-014 | UC-TELEMETRY-BATCH-002 A3 | integration (HTTP) | `phone-1` enrolled with `FP_A`; `BATCH_3_2` accepted with body `B1` through a router on a first pool. | The pool is closed, `open_database` reopens the same file, a new device router sends `BATCH_3_2`. | `200`, body byte-identical to `B1`; 3 fixes and 2 samples. | Database reopened. |
| TC-053 | FR-TELEMETRY-BATCH-003 | UC-TELEMETRY-BATCH-002 | integration (HTTP) | `phone-1` enrolled with `FP_A`. | 10 identical `BATCH_3_2` sent concurrently on a multi-thread runtime. | All `200` with bodies equal to `R_3_2`; `phone-1` has exactly 3 fixes and 2 samples. | Concurrent resends of the same ids. |
| TC-054 | FR-TELEMETRY-BATCH-004 | UC-TELEMETRY-BATCH-002 A1 | integration (HTTP) | `phone-1` enrolled with `FP_A`. | 5 × `{"fixes":[fix-x, fix-y]}` and 5 × `{"fixes":[fix-y, fix-z]}` sent concurrently. | All `200`, each body naming its two ids in order; `phone-1` has exactly 3 fixes: `fix-x`, `fix-y`, `fix-z`. | Concurrent overlapping batches. |

## Rejected batches

TC-035 and TC-036 (existing, redefined) cover identity before body and the fix field rules.

| ID | FR | UC | Level | Given | When | Then | Corner cases |
| --- | --- | --- | --- | --- | --- | --- | --- |
| TC-055 | FR-TELEMETRY-BATCH-007, FR-TELEMETRY-BATCH-008, FR-TELEMETRY-005 | UC-TELEMETRY-BATCH-001 E2 | integration (HTTP) | `phone-1` enrolled with `FP_A`; `VALID` accepted; last contact `L1`. | `{"samples":[S1']}` where `S1'` is `S1` with one change: no `battery`; `battery` `72`; no `network`; `battery.level` -1, 101, 50.5, `"72"`, missing; `battery.charging` `"true"`, 1, missing; `network.type` `"WIFI"`, `"ethernet"`, `""`, missing; `network.signal` -151, 1, -90.5, `"-90"`; `network` `{"type":"none","signal":-90}`; `ts` 0, -1, missing; `id` missing. | Each `400` with a message containing the path of the problem (`samples[0].battery`, `samples[0].battery.level`, `samples[0].network.signal`, `samples[0].ts`, …); nothing stored; last contact `L1`. | Every sample rule, `none` with signal. |
| TC-056 | FR-TELEMETRY-BATCH-007, FR-TELEMETRY-BATCH-008 | UC-TELEMETRY-BATCH-001 E2 | integration (HTTP) | As TC-055. | `{}`; `{"fixes":[],"samples":[]}`; `[]`; `null`; `"x"`; `{"fixes":{}}`; `{"fixes":"x"}`; `{"samples":[1]}`; 501 fixes; 501 samples; 500 fixes and 501 samples; fix ids `""`, 65 × `z`, `fix 1`, `fix.1`, `fix/1`, `fixñ`, `1` (number), `null`. | Each `400`; for the ids the message contains `fixes[0].id`; nothing stored; last contact `L1`. | Empty batch, wrong shapes, one over each limit, every forbidden id form. |
| TC-057 | FR-TELEMETRY-BATCH-007, FR-TELEMETRY-BATCH-008 | UC-TELEMETRY-BATCH-001 E2 | integration (HTTP) | As TC-055. | `{"fixes":[F2, F1, F2]}`; `{"samples":[S1, S1]}`. | Both `400`; messages contain `fixes[2].id` and `samples[1].id`; `fix-0002` not stored; last contact `L1`. | Duplicate id in the same list, one of them new. |
| TC-058 | FR-TELEMETRY-BATCH-015 | UC-TELEMETRY-BATCH-001 E3 | integration (HTTP) | As TC-055. | The #12 body `{"location":{"lat":40.0,"lon":-3.0,"acc":12.5,"ts":1700000000000,"prov":"fused"}}`; the same plus `"battery":{"level":72,"charging":false}`. | Both `400`; nothing stored; last contact `L1`. | Old single-fix body. |
| TC-059 | FR-TELEMETRY-BATCH-007, FR-TELEMETRY-BATCH-008 | UC-TELEMETRY-BATCH-001 E2 | integration (HTTP) | As TC-055. | `not json`; empty body; `{"fixes":[`; `VALID` padded with trailing spaces to exactly 1 048 576 bytes; the same padded to 1 048 577 bytes. | The three non-JSON bodies: `400`, message containing `JSON`. Exactly 1 MiB: `200`, body `{"fixes":["fix-0001"],"samples":[]}`. 1 MiB + 1 byte: `400` (not `413`), message containing `1 MiB`; nothing new stored. | Size limit boundary, truncated JSON. |
| TC-060 | FR-TELEMETRY-BATCH-008 | UC-TELEMETRY-BATCH-001 E2 | integration (HTTP) | As TC-055. | Fixes `n-1`, `n-2` (valid), `n-3` with `lat` 91, and a valid sample `s-new`; then the same batch without `n-3`. | First: `400`, message contains `fixes[2].lat`; nothing stored; last contact `L1`. Second: `200`, body `{"fixes":["n-1","n-2"],"samples":["s-new"]}`; `n-1`, `n-2` and `s-new` stored. | Valid items of a rejected batch are neither stored nor marked as received. |
| TC-061 | FR-TELEMETRY-BATCH-016 | UC-TELEMETRY-BATCH-001 E2 | integration (HTTP) | `phone-1` enrolled with `FP_A`. | Each body twice: `{"fixes":[F1 with lat 91]}`; `not json`; `{"fixes":[F1, F1]}`; `{}`; `VALID` padded to 1 048 577 bytes. | Every response `400`; the two bodies of each pair are byte-identical; nothing stored. | Repeated rejected action. |

## Storage failure

| ID | FR | UC | Level | Given | When | Then | Corner cases |
| --- | --- | --- | --- | --- | --- | --- | --- |
| TC-062 | FR-TELEMETRY-BATCH-008, FR-TELEMETRY-006 | UC-TELEMETRY-BATCH-001 E4 | integration (HTTP) | `phone-1` enrolled with `FP_A`; `VALID` accepted, last contact `L1`; the storage-fault trigger installed (aborts a fix with `lat` 10.5). | `{"fixes":[{"id":"ok-1","lat":1.5,…}, F2],"samples":[S1]}`; then the trigger is dropped and the same batch is sent again. | First: `503`; `phone-1` still has only `fix-0001` and no samples; last contact `L1`. Second: `200`, body `{"fixes":["ok-1","fix-0002"],"samples":["s-1"]}`; `ok-1`, `fix-0002` and `s-1` stored. | Failure after part of the batch was written; full resend afterwards. |
| TC-063 | FR-TELEMETRY-BATCH-008 | UC-TELEMETRY-BATCH-001 E4 | integration (HTTP) | `phone-1` enrolled with `FP_A`; the router's pool is closed. | `VALID` with `FP_A`. | `503`; after reopening the file, `phone-1` has no fixes, no samples and no last contact. | Database unavailable. |

## Contract

| ID | FR | UC | Level | Given | When | Then | Corner cases |
| --- | --- | --- | --- | --- | --- | --- | --- |
| TC-064 | FR-TELEMETRY-BATCH-011 | UC-TELEMETRY-BATCH-003 | integration (HTTP) | `phone-1` enrolled with `FP_A`; `server/README.md` read from the repository. | The first `json` code block after the README heading that names `POST /telemetry/{device}` is sent as the body. | `200`, and the response lists every fix and sample `id` of that example in order. | The documented example is a valid batch. |
| TC-065 | FR-TELEMETRY-BATCH-011 | UC-TELEMETRY-BATCH-003 | unit (document) | `server/README.md`. | Its `POST /telemetry/{device}` section is read. | It contains `fixes`, `samples`, `battery`, `charging`, `network`, `signal`, `500`, `1 MiB`, `200`, `400`, `401`, `503`, and states that `401` and `503` may be resent and `400` must not. | Contract complete; retry guidance (also checked in review). |

## Flows end to end

| ID | FR | UC | Level | Given | When | Then | Corner cases |
| --- | --- | --- | --- | --- | --- | --- | --- |
| TC-066 | FR-TELEMETRY-BATCH-001, FR-TELEMETRY-BATCH-002, FR-TELEMETRY-BATCH-003, FR-TELEMETRY-BATCH-004, FR-TELEMETRY-BATCH-012 | UC-TELEMETRY-BATCH-001, UC-TELEMETRY-BATCH-002 | end-to-end | The server binary running on an empty file; `phone-1` enrolled with `FP_A` by the CLI. | Over TCP to the device listener: `BATCH_3_2`; `BATCH_3_2` again; then fixes `fix-a`, `fix-b`, `fix-new` between `t0` and `t1`. | `200` with `R_3_2`; second response with the same status line and the same body; third `200` with `{"fixes":["fix-a","fix-b","fix-new"],"samples":[]}`; `phone-1` has 4 fixes and 2 samples; last contact in `[t0, t1]`. | Feature path 1. |
| TC-067 | FR-TELEMETRY-BATCH-007, FR-TELEMETRY-BATCH-008 | UC-TELEMETRY-BATCH-001 E2 | end-to-end | As TC-066. | Over TCP: fixes `F1` and `F2` with `lat` 91. | `400` with a body containing `fixes[1].lat`; `phone-1` has no fixes. | Feature path 2. |
| TC-068 | FR-TELEMETRY-BATCH-014 | UC-TELEMETRY-BATCH-002 A3 | end-to-end | As TC-066; `BATCH_3_2` accepted over TCP with body `B1`. | `SIGTERM` to the server; the binary is started again on the same file; `BATCH_3_2` over TCP. | `200`, body byte-identical to `B1`; `phone-1` has 3 fixes and 2 samples. | Real server restart. |

## Coverage

| Requirement | Cases |
| --- | --- |
| FR-TELEMETRY-001 | TC-027, TC-030, TC-042, TC-038 |
| FR-TELEMETRY-002 | TC-027, TC-030, TC-042, TC-038 |
| FR-TELEMETRY-003 | TC-022, TC-033, TC-034 |
| FR-TELEMETRY-004 | TC-035 |
| FR-TELEMETRY-005 | TC-036, TC-055 |
| FR-TELEMETRY-006 | TC-033, TC-036, TC-037, TC-062 |
| FR-TELEMETRY-007 | TC-039, TC-040 |
| FR-TELEMETRY-008 | TC-037, TC-041 |
| FR-TELEMETRY-BATCH-001 | TC-027, TC-028, TC-029, TC-031, TC-042, TC-043, TC-044, TC-045, TC-066 |
| FR-TELEMETRY-BATCH-002 | TC-027, TC-042, TC-043, TC-045, TC-049, TC-066 |
| FR-TELEMETRY-BATCH-003 | TC-030, TC-053, TC-066 |
| FR-TELEMETRY-BATCH-004 | TC-049, TC-054, TC-066 |
| FR-TELEMETRY-BATCH-005 | TC-050 |
| FR-TELEMETRY-BATCH-006 | TC-046 |
| FR-TELEMETRY-BATCH-007 | TC-036, TC-048, TC-050, TC-055, TC-056, TC-057, TC-059, TC-060, TC-067 |
| FR-TELEMETRY-BATCH-008 | TC-036, TC-055, TC-056, TC-057, TC-059, TC-060, TC-062, TC-063, TC-067 |
| FR-TELEMETRY-BATCH-009 | TC-035, TC-033 |
| FR-TELEMETRY-BATCH-010 | TC-037, TC-041 |
| FR-TELEMETRY-BATCH-011 | TC-064, TC-065 |
| FR-TELEMETRY-BATCH-012 | TC-030, TC-042, TC-066 |
| FR-TELEMETRY-BATCH-013 | TC-047 |
| FR-TELEMETRY-BATCH-014 | TC-051, TC-052, TC-068 |
| FR-TELEMETRY-BATCH-015 | TC-029, TC-058 |
| FR-TELEMETRY-BATCH-016 | TC-061 |

| Use case | Cases |
| --- | --- |
| UC-TELEMETRY-BATCH-001 | TC-027–TC-029, TC-031, TC-033–TC-037, TC-039–TC-048, TC-055–TC-063, TC-066, TC-067 |
| UC-TELEMETRY-BATCH-002 | TC-030, TC-049–TC-054, TC-066, TC-068 |
| UC-TELEMETRY-BATCH-003 | TC-064, TC-065 |
