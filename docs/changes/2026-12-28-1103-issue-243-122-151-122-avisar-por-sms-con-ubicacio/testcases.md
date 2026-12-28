# Test cases — #243 (part of #151), component `locator`

Locator part of `docs/changes/2026-12-26-2339-issue-151-122-avisar-por-sms-con-ubicacion-y-llam/testcases.md`. TC, FR and UC
IDs of that file are kept (TC-050 … TC-070, TC-072, TC-073 as they apply to the locator); contract tests are new
(TC-075 …). In the tables, `FR-nnn` / `UC-nnn` stand for `FR-ANTIALERT-nnn` / `UC-ANTIALERT-nnn`; other subjects are written in full.

Levels: **U** JVM unit, **I** JVM integration (public behaviour with real collaborators: MockWebServer for the device API and
websocket, in-memory persistent store that survives a new locator instance, fakes for SMS sender, dialer, location source,
clock/zone, connectivity). **D** static check (JVM test that reads the manifest or the README). No device, no emulator.
All numbers are fake (`+34600000000`, `+33600000000`, `+34611111111`), locations fake (40.0, -3.0), device name "Móvil de ejemplo".

## Query, stored list, no repeats

| TC | FR / UC | Lvl | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-050 | FR-036 · UC-012 | I | The locator queries `GET /anti-theft-alerts/{device}` once at service start; on websocket `RELOAD_ANTI_THEFT` (id 42) it queries, then POSTs ack `{"id":42,"status":"ok"}`; when the query returns `500` the ack is `{"id":42,"status":"error"}`. After a failed query, on the next regained connectivity it queries again (request count on MockWebServer goes 1 → 2). | ack ok/error; retry on connectivity |
| TC-051 | FR-037 · UC-012 | I | After a `200` query the store holds device name, active activation with `ends_at` and the numbers; a new locator instance on the same store (restart), with the server down, alerts an event from them. A failing query (`500`, malformed body) leaves the stored data untouched. | restart; failure keeps data |
| TC-052 | FR-038 · UC-013 | I | The same event (`activation_id` 7, `ACTIVATED`, `at` T) appears in `pending` in two queries, and again after a restart: the SMS fake records one send per number and the dialer one call per number in total. | no repeat |
| TC-053 | FR-039, 044 · UC-013 | I | Two new pending events `ACTIVATED`, `RENEWED` arrive while an alert for an earlier one is running (dialer held mid-round): after it finishes they are alerted in `at` order, never overlapping (recorded intervals do not intersect). Numbers used are the last stored list when each alert starts (list changed by a query during the first alert). | queueing; list snapshot at start |

## Which events are alerted

| TC | FR / UC | Lvl | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-054 | FR-040, 041 · UC-014 | I | Offline for a while; on reconnect `pending` has two new events, `RENEWED` (earlier) and `RENEWED` (later), the activation still current: one SMS per number and one call round for the later one only; the earlier event's results are POSTed with sms and call `not_sent_offline` for every number, `at` null. | older → not_sent_offline |
| TC-055 | FR-041 · UC-014 | I | `ACTIVATED` and `DEACTIVATED` (and a variant with `EXPIRED`) both new in the same query: zero SMS, zero calls; both events are POSTed entirely `not_sent_offline`. If `ACTIVATED` was already alerted before, a `DEACTIVATED` alone is alerted normally. | nothing sent |
| TC-056 | FR-044 · UC-013 | I | Numbers [A, B, C]: the sender records A, B, C before the dialer records its first call; calls go A, B, C. | order |

## Texts

| TC | FR / UC | Lvl | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-057 | FR-045 · UC-013 | U | Device "Móvil de ejemplo", zone Europe/Madrid: ACTIVATED at 10:05 → first line `Atalaya: modo antirrobo ACTIVADO en Móvil de ejemplo, 10:05`; RENEWED at 10:20 → `Atalaya: modo antirrobo RENOVADO en Móvil de ejemplo hasta las 11:20`; DEACTIVATED at 10:40 → `... DESACTIVADO en Móvil de ejemplo, 10:40`; EXPIRED at 11:05 → `Atalaya: modo antirrobo TERMINADO en Móvil de ejemplo a las 11:05 (1 hora sin renovar)`. Each is followed by `\n` and the location line. Another zone shifts the hour. | four texts; midnight wrap (RENEWED at 23:30 → `hasta las 00:30`) |
| TC-058 | FR-046 · UC-013 | U | Latest fix lat 40.0, lon -3.0, acc 12.4, 10:04 same day as the SMS: `Ubicación de las 10:04, ±12 m: https://www.openstreetmap.org/?mlat=40.00000&mlon=-3.00000#map=17/40.00000/-3.00000`. Acc 12.5 and 12.6 → `±13 m`; lat 40.123456 → `40.12346`; negative lon keeps `-`; decimal point with a comma default locale. Fix from the previous day → `Ubicación de las dd/mm HH:MM, ...`. No fix → `Sin ubicación`. The location source fake records zero requests for a new fix. | rounding; locale; no fresh fix |
| TC-059 | FR-047 · UC-013 | I | A long device name makes the text exceed one SMS: the sender fake is asked for a multipart send; all parts accepted → `sent`; one part failing → `failed` with a reason. | multipart |

## Calls

| TC | FR / UC | Lvl | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-060 | FR-048 · UC-013 | I | Fake clock: each call is hung up at dialing start + 30 000 ms (not at 29 999 ms); the next call starts only after the previous hang-up, in list order, whether or not the fake says it was answered. | timing boundary |
| TC-061 | FR-049 · UC-013 | I | Dialing B throws `no service`: B `failed` `no_service`, the round continues with C; A and C `done` with `at` = dialing start by the device clock. | continue round |
| TC-062 | FR-050; FR-CALLSCREEN-024 · UC-013 | I | Call policy active in whitelist mode with the alert numbers not allowed: alert calls are made and the screening does not hang them up; a non-alert call during the round is still screened. The call screening itself uses none of the new permissions. | policy bypass limited |

## Results

| TC | FR / UC | Lvl | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-063 | FR-051 · UC-013 | I | Each SMS and each call result is POSTed to `/anti-theft-alerts/{device}/results` as soon as obtained: MockWebServer sees the POSTs interleaved with the fake's progress (first SMS result before the second SMS is sent), each with `activation_id`, `type`, `at`, name, number and `sms` or `call`. | immediate |
| TC-064 | FR-051 · UC-015 | I | Server down (`500`, then no connection): results are stored and sent after reconnect, also after a locator restart in between; each is sent exactly once. A `200` removes it from the store; `400` drops it; `401`/`503` keep it. | restart; per-code handling |
| TC-065 | FR-042 · UC-015 | I | Stored active activation with `ends_at` E, no network. At E−1 ms nothing is sent; at E an `EXPIRED` alert (`at` = E) with the TERMINADO text goes to the stored numbers (SMS then calls), the activation is marked closed. Same with network. Restart after E does not alert again. | boundary E |
| TC-066 | FR-042, 052 · UC-015 | I | After the local end alert the query shows `EXPIRED` in `pending`: no new SMS or calls; the stored results are POSTed. Before the server registers `EXPIRED`, `POST results` gets `404` (`event not found`): the results are kept and retried on the next query. | results first; 404 retry |
| TC-067 | FR-043, 052 · UC-015 | I | After the local end alert the query shows the activation renewed (`RENEWED` new, active again, no `EXPIRED`): the local end's results are discarded (never POSTed), `RENEWED` is alerted per FR-039–041, the stored current activation is the query's. Same with `DEACTIVATED` instead. | discard |

## Permissions, privacy, documentation

| TC | FR / UC | Lvl | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-068 | FR-055 · UC-016 | I | Sender throws `SecurityException`: every SMS `failed` `no_permission`, calls still made. Dialer lacks permission: every call `failed` `no_permission`, SMS still sent. Hang-up capability missing: call `done`, left up, no crash; location tracking and the websocket keep working. Fake failure kinds map to `radio_off`, `no_service`, `error`. | each reason |
| TC-069 | FR-056 · UC-016 | I | Capture all log output during every scenario above: no number, name, SMS text or coordinate. The store holds only the list (FR-037) and unsent results. | log scan; store content |
| TC-070 | FR-053; FR-FGSERVICE-007, 008, 009; FR-CALLSCREEN-024 · UC-016 | D | Merged manifest of the built app declares `SEND_SMS`, `CALL_PHONE`, `ANSWER_PHONE_CALLS` together with the previous list (including `READ_CONTACTS`, `ACTIVITY_RECOGNITION`, `SCHEDULE_EXACT_ALARM`, `SYSTEM_ALERT_WINDOW`); it does not declare `RECEIVE_SMS`, `READ_SMS`, `READ_CALL_LOG`, `READ_PHONE_STATE`, `PROCESS_OUTGOING_CALLS`, `CAMERA`, `RECORD_AUDIO`, nor foreground service type `phoneCall`, `camera`, `microphone`; any other permission fails the test. The existing permissions test is updated. | forbidden list; unknown permission |
| TC-072 | FR-010, 056 · UC-016 | D | Scan of the locator's sources, tests and README finds only example numbers and fake coordinates; no real-looking number outside the allowed list. | |
| TC-073 | FR-069, FR-CALLSCREEN-025 | D | `apps/locator/README.md` mentions the SMS texts, SMS-then-calls order, the 30 s hang-up, offline behaviour (latest event only, `not_sent_offline`, local end alert), the three new permissions with the grant command, that the call policy does not cut alerts, that without `ANSWER_PHONE_CALLS` calls cannot be hung up, SIM fixed dialing (`FR-FDN`) and the manual checklist. A test greps these key phrases. | |

## Contract tests (`docs/specifications/anti-theft-alerts/contract.md`)

The locator is the consumer: it parses what the server sends and produces what the server accepts. Expected values are the
literals of the contract's examples, byte for byte where JSON is compared as a tree.

| TC | FR / UC | Lvl | Given / When / Then | Corners |
|---|---|---|---|---|
| TC-075 | FR-036, 037 · UC-012 | I (contract) | MockWebServer answers route 1 with the contract's first example (active, two numbers, one `ACTIVATED` pending). The request seen is `GET /anti-theft-alerts/{device}` with no body, no query, with the device identity as the other device routes. The store then holds name "Móvil de ejemplo", activation 7, `ends_at` 1700003900000, numbers [Ejemplo A `+34600000000`, Ejemplo B `+33600000000`] in that order, and the event is alerted. | order of numbers |
| TC-076 | FR-036, 037 · UC-012 | I (contract) | Route 1 answers the "without activation and numbers" example (`activation_id` null, `active` false, `ends_at` null, `numbers` [], `pending` []): the store holds no activation and an empty list; no SMS, no call; ack `ok` when prompted. Unknown extra field in the body is ignored. | nulls; empty; tolerant reader |
| TC-077 | FR-036 · UC-012 | I (contract) | Route 1 answers `401` (`unauthorized\n`), `503` (`database unavailable\n`), `404`, a non-JSON body, JSON missing `numbers`: each counts as a failed query: stored data intact, nothing alerted, ack `error` when it was prompted by a command. | each failure |
| TC-078 | FR-051 · UC-013 | I (contract) | With numbers [A, B] and `ACTIVATED` at 1700000000000, device clock fake so that A's SMS is sent at 1700000004000, B's SMS fails `no_service` at 1700000005000 and B's call starts at 1700000006000: the POST bodies, merged per number, as JSON trees equal the contract's request example (`activation_id` 7, `type`, `at`; elements with exactly the keys `name`, `number`, `sms`/`call`; each status object exactly `status`, `at`, `reason`; `reason` null for `sent`/`done`). `Content-Type: application/json`; body under 64 KiB; at most 20 results; no repeated `number` in one body. | exact key sets; literals |
| TC-079 | FR-041, 051 · UC-014 | I (contract) | An older event not alerted produces the contract's offline example: `RENEWED` at 1700000300000, `sms` and `call` `{"status":"not_sent_offline","at":null,"reason":null}` for A (and for each other recipient). | null at/reason |
| TC-080 | FR-049, 055 · UC-013, 016 | I (contract) | Every status the locator can produce is one of the table's valid combinations: `sent`/`done` with integer `at` ≥ 0 and `reason` null; `failed` with integer `at` and `reason` in `no_service`, `radio_off`, `no_permission`, `error`; `not_sent_offline` with nulls; `sent` only for `sms`, `done` only for `call`; `pending` never sent. Checked over the failure kinds of TC-068. | no invalid body |
| TC-081 | FR-051, 052 · UC-015 | I (contract) | The `200` response of route 2 (the contract's response example) is parsed and the stored result is removed; extra or missing fields in it do not matter beyond the `200`. `404` `event not found` keeps the result and retries after the next query; `400` `invalid result: ...` drops it (not retried, not blocking later results); `401`, `503`, `418`, connection reset keep it for later. | each code |
| TC-082 | FR-036 · UC-012 | I (contract) | The command `{"id":42,"type":"RELOAD_ANTI_THEFT","status":"sent","created_at":1700000001000}` arrives on the websocket and in `GET /commands/{device}`: the locator queries route 1 and acks `ok` after `200`, `error` otherwise. Two such commands in a row cause two queries and no repeated alert (idempotent). | via ws and list; double |
| TC-083 | FR-036 · UC-012 | I (contract) | A command of an unknown type (`{"id":43,"type":"SOMETHING_NEW",...}`) is acked `error` and does not query route 1. | unknown type |
| TC-084 | FR-038, 051 · UC-013 | I (contract) | An event is identified by `(activation_id, type, at)`: two pending events with the same `type` and `at` but different `activation_id` are two events (both alerted or both handled by FR-040); the same triple in a repeated `pending` is one. The POST uses the exact integers received, no rounding. | identity triple |

## Coverage

Locator requirements, with the test cases that prove them:

- FR-ANTIALERT-010: TC-072
- FR-ANTIALERT-036: TC-050, TC-075, TC-076, TC-077, TC-082, TC-083
- FR-ANTIALERT-037: TC-051, TC-075, TC-076
- FR-ANTIALERT-038: TC-052, TC-084
- FR-ANTIALERT-039: TC-053
- FR-ANTIALERT-040: TC-054
- FR-ANTIALERT-041: TC-054, TC-055, TC-079
- FR-ANTIALERT-042: TC-065, TC-066
- FR-ANTIALERT-043: TC-067
- FR-ANTIALERT-044: TC-053, TC-056
- FR-ANTIALERT-045: TC-057
- FR-ANTIALERT-046: TC-058
- FR-ANTIALERT-047: TC-059
- FR-ANTIALERT-048: TC-060
- FR-ANTIALERT-049: TC-061, TC-080
- FR-ANTIALERT-050: TC-062
- FR-ANTIALERT-051: TC-063, TC-064, TC-078, TC-079, TC-081, TC-084
- FR-ANTIALERT-052: TC-066, TC-067, TC-081
- FR-ANTIALERT-053: TC-070
- FR-ANTIALERT-055: TC-068, TC-080
- FR-ANTIALERT-056: TC-069, TC-072
- FR-ANTIALERT-069 (locator README): TC-073
- FR-FGSERVICE-007, FR-FGSERVICE-008, FR-FGSERVICE-009: TC-070
- FR-CALLSCREEN-024: TC-062, TC-070
- FR-CALLSCREEN-025: TC-073

Not in this component: FR-ANTIALERT-054 (agent), 001–035 and 057–068 (server and panel).

Use cases: UC-ANTIALERT-012: TC-050, 051, 075, 076, 077, 082, 083 · UC-ANTIALERT-013: TC-052, 053, 056–063, 078, 084 · UC-ANTIALERT-014: TC-054, 055, 079 · UC-ANTIALERT-015: TC-064–067, 081 · UC-ANTIALERT-016: TC-068–070, 072, 080.
