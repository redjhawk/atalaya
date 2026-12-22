# Test cases: lock schedules and lock state (#127)

Specification: `docs/specifications/lock-schedules/functional.md`. Use cases: `UC-LOCK-001` (read and replace schedules),
`UC-LOCK-002` (reject an invalid set), `UC-LOCK-003` (device reads its schedules), `UC-LOCK-004` (manual lock),
`UC-LOCK-005` (commands at each slot change), `UC-LOCK-006` (apply new schedules, notify the device), `UC-LOCK-007`
(ack updates lock state), `UC-LOCK-008` (read lock state), `UC-LOCK-009` (schedule timezone), `UC-LOCK-010` (restart),
`UC-LOCK-011` (delete a device). Feature path: `feature-path.md`. Component: server.

## Fixtures and conventions

- **Integration** cases run `device_router` and `panel_router` in process (`tower::ServiceExt::oneshot`) against one
  temporary SQLite database opened with `open_database`, both sharing the pool (as `server/tests/common`). Devices are
  enrolled with the real enrolment code.
- **Controlled clock.** Time is a boundary. The server's "now" and the slot-change tick are driven by the test through
  the seam the tests stage chooses (an injected clock plus a call that runs the slot-change check). Cases that need it
  are marked *clock*. If the tests stage cannot get a controlled clock it reports that as blocked and does not weaken
  them. "Within 1 minute" (FR-LOCK-046, FR-LOCK-059) is proven by advancing the clock to `change + 60 s` and running one
  tick.
- Fake values: devices `dev-a`, `dev-b`, `dev-gone` (never enrolled); fingerprints `FP_A` (64 × `a`), `FP_B` (64 × `b`),
  `FP_UNKNOWN` (64 × `f`); `dev-rev` is revoked. Zone `Europe/Madrid` unless a case says otherwise. Times are written as
  local time with the UTC instant in brackets.
- Schedule `NIGHT` = `{"days":["mon","tue","wed","thu","fri"],"start":"22:00","end":"07:00","enabled":true}`.
  `MON_NIGHT` = `{"days":["mon"],"start":"22:00","end":"07:00","enabled":true}`. `ALLDAY` = two enabled schedules with all
  seven days, `00:00`–`12:00` and `12:00`–`00:00`.
- "Pending LOCK/UNLOCK count" = the number of `LOCK`/`UNLOCK` in `pending`, read through `GET /commands/{device}` is not
  possible without consuming them, so it is read as: the commands the device receives on its next
  `GET /commands/{device}` (which moves them to `sent`).
- "Same rejection as telemetry" = the response (status, content-type, body bytes) equals the one `POST /telemetry/{device}`
  gives in the same case.
- "Nothing changed" = `GET` lock-schedules, `GET` lock-state and the device's next `GET /commands/{device}` equal their
  values before the request. Everything is read back through the API.
- DB failure cases make the database unusable through a real mechanism (closing the pool, or a trigger/read-only
  connection), not a mock of the module.

## Cases

### Schedules in the panel

| TC | Covers | Level | Given / When / Then | Corners |
| --- | --- | --- | --- | --- |
| TC-001 | FR-LOCK-001, FR-LOCK-003, UC-LOCK-001 | integration | Given `dev-a` enrolled, never given schedules. When panel `GET /policies/dev-a/lock-schedules`. Then `200` and body `{"schedules":[]}`. | empty result |
| TC-002 | FR-LOCK-001, FR-LOCK-002, FR-LOCK-004, UC-LOCK-001 | integration | Given `dev-a`. When `PUT` `{"schedules":[A,B]}` with A = `{"days":["fri","mon"],"start":"22:00","end":"07:00","enabled":false}`, B = `{"days":["sat"],"start":"14:00","end":"16:00","enabled":false}`, extra field `"x":1` in A. Then `200` with exactly `[A without x, B]` in that order, `days` order `fri, mon`, each with exactly the four fields; a later `GET` returns the identical body. | order of schedules and of `days`; unknown fields ignored |
| TC-003 | FR-LOCK-002, FR-LOCK-003, UC-LOCK-001 | integration | Given `dev-a` with two stored schedules. When `PUT` one schedule C, then `PUT` `{"schedules":[]}`. Then after the first `GET` is `[C]` only; after the second `GET` is `{"schedules":[]}` and the `PUT` answered `200` `{"schedules":[]}`. | replace, not merge; empty set |
| TC-004 | FR-LOCK-001, UC-LOCK-001 | integration | Given `dev-rev` revoked with stored schedules. When `GET` and `PUT` with and without a fingerprint header. Then `200` with the same body in both header cases. | revoked; header ignored |
| TC-005 | FR-LOCK-002, FR-LOCK-004 | integration | When `PUT` a schedule with `"start":"22:00","end":"07:00"` (crosses midnight) and one with `"start":"00:00","end":"23:59"`. Then `200` and both returned unchanged. | boundary hours |
| TC-006 | FR-LOCK-005, FR-LOCK-006, UC-LOCK-002 | integration | Given `dev-a` with `[NIGHT]`. When `PUT` each invalid body in turn: not JSON; `{}`; `{"schedules":"x"}`; a list; 51 schedules; a body over 64 KiB; `days` missing / `[]` / `["monday"]` / `["MON"]` / `[1]` / `["mon","mon"]`; `start` missing / `"7:00"` / `"24:00"` / `"22:60"` / `"22:00:00"` / `2200`; `end` the same; `start` = `end` (`"22:00"`,`"22:00"`); `enabled` missing / `"true"` / `1`. Then each answers `400` with a text body that names the problem (contains the field name, e.g. `days`, `start`, `enabled`, or `schedules`), and the schedules are still `[NIGHT]`. | one case per rule; 50 schedules accepted (TC-007) |
| TC-007 | FR-LOCK-005 | integration | When `PUT` exactly 50 valid schedules. Then `200` and `GET` returns 50. | boundary of the limit |
| TC-008 | FR-LOCK-005 | integration | When `PUT` a body with a valid first schedule and an invalid second (and the reverse). Then `400` naming the invalid one (the first problem found). | first problem named |
| TC-009 | FR-LOCK-006, FR-LOCK-054, UC-LOCK-002 | integration | Given `dev-a` with `[NIGHT]`, no pending commands, a manual `UNLOCK` in force. When `PUT` an invalid body mixing a valid schedule. Then `400`; "nothing changed" holds: schedules `[NIGHT]`, lock-state `desired` unchanged (still `NORMAL` from the manual order), no `RELOAD_LOCK_SCHEDULES` or `LOCK`/`UNLOCK` created. | rejected PUT keeps the manual order |
| TC-010 | FR-LOCK-007, UC-LOCK-001 | integration | When `GET` and `PUT` `/policies/dev-gone/lock-schedules`, `PUT` with a valid body and with an invalid body. Then all `404`; the invalid-body `PUT` is `404`, not `400`; nothing stored (a later enrolment of `dev-gone` shows `[]`). | 404 over 400 |
| TC-011 | FR-LOCK-008 | integration | Given `dev-a`, `dev-b` with different schedules, `dev-b` with `desired` `NORMAL` and no commands. When `PUT` `ALLDAY` on `dev-a`. Then `GET` for `dev-b` is unchanged, `dev-b` lock-state `desired` is `NORMAL`, `dev-b`'s commands are empty. | isolation |
| TC-012 | FR-LOCK-009 | integration | When two `PUT`s with different sets S1 and S2 run concurrently on `dev-a` (repeated 20 times). Then the final `GET` equals exactly S1 or exactly S2, never a mix, and both answered `200`. | concurrency |

### Schedules in the device API

| TC | Covers | Level | Given / When / Then | Corners |
| --- | --- | --- | --- | --- |
| TC-013 | FR-LOCK-010, UC-LOCK-003 | integration | Given `dev-a` (`FP_A`) with two stored schedules. When device API `GET /lock-schedules/dev-a` with `FP_A`. Then `200` and a body equal to the panel `GET` body, same order; after a new `PUT`, the next device `GET` returns the new set. | consistency with the panel |
| TC-014 | FR-LOCK-010 | integration | Given `dev-a` without schedules. When the device `GET`s with `FP_A`. Then `200` `{"schedules":[]}`. | empty |
| TC-015 | FR-LOCK-011, UC-LOCK-003 | integration | When `GET /lock-schedules/dev-a` with: no header; `FP_UNKNOWN`; `FP_B` (another device's); `GET /lock-schedules/dev-gone` with `FP_A`; `GET /lock-schedules/dev-rev` with the revoked device's own fingerprint. Then every one is `401` and the five responses are identical to each other and to the response of `POST /telemetry/<device>` in the same case. | no information leak |
| TC-016 | FR-LOCK-012 | integration | Given `dev-a` and `dev-b` with different schedules. When `dev-b` with `FP_B` asks `GET /lock-schedules/dev-a`. Then `401` and the body contains none of `dev-a`'s schedule values. | cross-device |

### Commands and delivery

| TC | Covers | Level | Given / When / Then | Corners |
| --- | --- | --- | --- | --- |
| TC-017 | FR-LOCK-013, FR-LOCK-014, UC-LOCK-004 | integration | Given `dev-a`, no connection. When panel `POST .../lock`, then device `GET /commands/dev-a`, then ack `ok` by HTTP. Then the `POST` returns `201` with exactly the keys `id, type, reason, status, created_at`, `type` `LOCK`, `reason` `manual`, `status` `pending`; the `GET` returns the same command with `status` `sent` and the five keys; the ack answers the same five keys with `status` `ok`. | exact field set at each surface |
| TC-018 | FR-LOCK-013, FR-LOCK-014, FR-LOCK-052 | integration | Given `dev-a`. When `PUT` any valid set and the device `GET`s commands. Then the list contains a `RELOAD_LOCK_SCHEDULES` with exactly `id, type, status, created_at` (no `reason`) and `status` `sent`. A `REQUEST_LOCATION` forced as before still has its four fields. | no `reason` on other types |
| TC-019 | FR-LOCK-014, FR-LOCK-013 | integration | Given `dev-a` with the command connection open (real WebSocket on the device listener). When the panel `POST`s `.../lock` and `PUT`s a schedule set. Then the connection receives, without any HTTP poll, the `LOCK` frame with five keys and `status` `sent` and a `RELOAD_LOCK_SCHEDULES` frame with four keys; the device acks both over the connection and receives the acknowledgement frame. | push; ack over WS |
| TC-020 | FR-LOCK-014 | integration | Given `dev-a` without connection and a `LOCK`/`UNLOCK`/`RELOAD_LOCK_SCHEDULES` pending. When the connection opens. Then the pending commands are delivered on opening and are then `sent`; opening again delivers nothing. | fallback queue |
| TC-021 | FR-LOCK-035, UC-LOCK-004 | integration | Given `dev-a` with a pending `LOCK` (id L). When the panel `POST`s `.../unlock` (creates U). Then the device `GET /commands/dev-a` returns U only; acking L answers `404` exactly as an unknown id does. | annulled never delivered |
| TC-022 | FR-LOCK-035 | integration | Given a `LOCK` already `sent` and one `ok`. When `POST .../unlock`. Then neither is annulled: ack of the `sent` one still answers `200`. | only pending is annulled |
| TC-023 | FR-LOCK-036, FR-LOCK-045 | integration | Given `dev-a` with a pending `LOCK` `manual`, and the clock reaches a slot change to `LOCKED` (*clock*). Then no second `LOCK` is created: the device receives exactly one `LOCK`. | no duplicate |

### Manual lock

| TC | Covers | Level | Given / When / Then | Corners |
| --- | --- | --- | --- | --- |
| TC-024 | FR-LOCK-037, UC-LOCK-004 | integration | Given `dev-a` with no pending `LOCK`/`UNLOCK`. When `POST /policies/dev-a/unlock` (empty body, then a garbage body, with and without a fingerprint header). Then `201` with a body `type` `UNLOCK`, `reason` `manual`, `status` `pending`; the ignored body and header change nothing. Same for `lock`. | body and header ignored |
| TC-025 | FR-LOCK-038, UC-LOCK-004 | integration | Given a pending `UNLOCK` `manual` with id U. When `POST .../unlock` again. Then `200` with the same `id` U and no second command (device receives one). | repeat |
| TC-026 | FR-LOCK-038 | integration | Given a pending `LOCK` with `reason` `schedule` (created by a `PUT` that covers now) (*clock*). When `POST .../lock`. Then `200`, same `id`, `reason` now `manual`; the device receives it with `reason` `manual`. | schedule becomes manual |
| TC-027 | FR-LOCK-039, UC-LOCK-004 | integration | Given a pending `LOCK` L. When `POST .../unlock`. Then `201` with a new `id` ≠ L, `type` `UNLOCK`; the device receives only it. | last order wins |
| TC-028 | FR-LOCK-040, UC-LOCK-004 | integration | Given `dev-a` with the connection open. When `POST .../lock` (new) and then `POST .../lock` again before any ack. Then the first answers `201` with `status` `sent` and the frame arrived before the response; the second is `200`, same `id`, and the frame is not repeated. With the connection open but the send failing (peer closed abruptly), the response is `201` with `status` `pending`. Without connection: `pending`. | send failure |
| TC-029 | FR-LOCK-041, FR-LOCK-031 | integration | Given `ALLDAY` stored and the clock inside a covered instant (*clock*). When `POST .../unlock` (new), `POST .../unlock` (200 repeat), `POST .../lock` after annulling, and the same for `dev-rev`. Then after each, `GET lock-state` has `desired` equal to the type of the last request (`NORMAL` / `LOCKED`), even though a schedule covers the instant. | all three paths; revoked |
| TC-030 | FR-LOCK-042 | integration | Given a `LOCK` delivered (`sent`). When `POST .../lock` again. Then `201` with a different `id`. | not pending |
| TC-031 | FR-LOCK-043 | integration | When 10 concurrent `POST`s, mixing `lock` and `unlock`, hit `dev-a` (repeated 20 times). Then the device's next `GET /commands/dev-a` has at most one `LOCK`/`UNLOCK`, and lock-state `desired` matches that command's type. | concurrency |
| TC-032 | FR-LOCK-044 | integration | When `POST /policies/dev-gone/lock` and `/unlock`. Then `404` for both; nothing created. | unknown device |

### Server-created commands at slot changes (*clock*)

Setup: `MON_NIGHT` stored for `dev-a` (`Europe/Madrid`), the `PUT`'s own commands consumed and acked, state `NORMAL`.

| TC | Covers | Level | Given / When / Then | Corners |
| --- | --- | --- | --- | --- |
| TC-033 | FR-LOCK-045, FR-LOCK-046, UC-LOCK-005 | integration | Given the setup, with the device not connected and the server receiving no requests. When the clock advances to Mon 22:00 Madrid in winter (21:00 UTC) + 60 s and the tick runs. Then the device's `GET /commands/dev-a` has one `LOCK` `schedule`; `lock-state` `desired` `LOCKED` and `state` still `NORMAL`. At Tue 07:00 + 60 s, one `UNLOCK` `schedule`. | no request needed; desired vs real |
| TC-034 | FR-LOCK-046, FR-LOCK-045 | integration | Same with the connection open. Then the `LOCK` frame arrives on it, `status` `sent`, without any HTTP request. | push |
| TC-035 | FR-LOCK-026, UC-LOCK-009 | integration | Same in summer: a Monday in July. Then the `LOCK` is created after 20:00 UTC (22:00 Madrid) and not after 19:59 UTC; the `UNLOCK` after 05:00 UTC Tue. Winter: not before 21:00 UTC. | DST offset both ways |
| TC-036 | FR-LOCK-045 | integration | When the tick runs repeatedly (every second for 3 minutes) across a slot change. Then exactly one `LOCK` is created. When the clock moves with no slot change, no `LOCK`/`UNLOCK` is created. | no duplicates; empty set |
| TC-037 | FR-LOCK-047, UC-LOCK-005 | integration | Given `NIGHT` (mon–fri 22:00–07:00), clock Tue 23:00, state `LOCKED`. When the panel `POST`s `unlock` and the device acks `ok`; the clock goes to Wed 07:00. Then no `UNLOCK` is created at 07:00 (device list empty); at Wed 22:00 a `LOCK` `schedule` is created. | redundant unlock suppressed |
| TC-038 | FR-LOCK-047 | integration | Given `NIGHT`, Tue 23:00 `POST lock` acked. When the clock reaches Wed 07:00 + 60 s. Then an `UNLOCK` `schedule` is created. | lock then end |
| TC-039 | FR-LOCK-032, FR-LOCK-047 | integration | Given a manual `UNLOCK` in force at 23:00 with a covering schedule. When the clock reaches 07:00 (a slot change). Then `desired` is the schedules' state (`NORMAL`) and the order no longer applies: a following `POST lock` at 08:00 is a new order. At 22:00, `desired` `LOCKED` with a `LOCK` `schedule`. | order ends at the first change |
| TC-040 | FR-LOCK-032 | integration | Given no enabled schedules (all `enabled:false`) and a manual `LOCK` at some instant. When the clock advances a week. Then `desired` stays `LOCKED` and no command is created; a `PUT` ends it (TC-044). | disabled schedules cause no change |
| TC-041 | FR-LOCK-048, UC-LOCK-005 | integration | Given `22:00–07:00` and `06:00–08:00` (every day). When the clock crosses 07:00 and then 08:00. Then no command at 07:00; one `UNLOCK` `schedule` at 08:00. | overlap |
| TC-042 | FR-LOCK-048 | integration | Given chained `20:00–22:00` and `22:00–23:00`. When the clock crosses 22:00. Then no command; an `UNLOCK` at 23:00. | adjacent |
| TC-043 | FR-LOCK-030, FR-LOCK-045 | integration | Given only disabled schedules. When the clock crosses their start and end. Then `desired` `NORMAL`, no `LOCK`/`UNLOCK`. | disabled |

### Replacing schedules while an order or state is in force

| TC | Covers | Level | Given / When / Then | Corners |
| --- | --- | --- | --- | --- |
| TC-044 | FR-LOCK-033, FR-LOCK-049, UC-LOCK-006 | integration | Given a manual `UNLOCK` in force with a covering schedule (the instant is covered), acked. When `PUT` the same `ALLDAY`. Then `desired` `LOCKED`; the device receives a `RELOAD_LOCK_SCHEDULES` and a `LOCK` `schedule` (*clock*). | PUT ends the order |
| TC-045 | FR-LOCK-049, UC-LOCK-006 | integration | Given `desired` `NORMAL`, empty schedules. When `PUT` `ALLDAY`. Then `201`-free `200`, and the device receives `RELOAD_LOCK_SCHEDULES` and `LOCK` with `reason` `schedule`, both `sent`. | covers now |
| TC-046 | FR-LOCK-049 | integration | Given `ALLDAY` and `desired` `LOCKED` acked. When `PUT` `{"schedules":[]}`. Then `desired` `NORMAL` and the device receives `RELOAD_LOCK_SCHEDULES` and `UNLOCK` `schedule`. | uncovered now |
| TC-047 | FR-LOCK-045 | integration | Given `desired` `LOCKED` by `ALLDAY`. When `PUT` a different set that still covers the instant. Then a `RELOAD_LOCK_SCHEDULES` is created but no `LOCK`/`UNLOCK`. When the set leaves `NORMAL` unchanged: also none. | desired unchanged |
| TC-048 | FR-LOCK-033 | integration | Given a manual `LOCK` in force and uncovering schedules. When `PUT` a set that does not cover now. Then `desired` `NORMAL` and an `UNLOCK` `schedule` is created. | order replaced by schedule state |
| TC-049 | FR-LOCK-052, FR-LOCK-053, UC-LOCK-006 | integration | When `PUT` the same set twice before the device reads commands; and `PUT` `{"schedules":[]}` on a device without schedules. Then each accepted `PUT` yields a `RELOAD_LOCK_SCHEDULES`, but only one pending exists after the two `PUT`s (device receives one); the empty `PUT` creates one on a clean device. After delivery, a new `PUT` creates a new one with a new `id`. | dedupe; empty set; equal set |
| TC-050 | FR-LOCK-054, FR-LOCK-016 | integration | Given `LOCKED` state. When the device acks a `RELOAD_LOCK_SCHEDULES` with `ok`. Then lock-state is unchanged. | reload ack |
| TC-051 | FR-LOCK-051 | integration | Given `dev-rev` revoked. When `PUT` covering `ALLDAY` and a slot change passes (*clock*). Then the `LOCK`/`RELOAD_LOCK_SCHEDULES` are created and stay `pending` (visible to the connection after re-enrolment or through `GET` that is rejected `401`); verified by the panel `POST lock` returning `201` `pending` and lock-state `desired` `LOCKED`. | revoked device |

### Lock state and acks

| TC | Covers | Level | Given / When / Then | Corners |
| --- | --- | --- | --- | --- |
| TC-052 | FR-LOCK-015, FR-LOCK-055, FR-LOCK-056, UC-LOCK-008 | integration | Given `dev-a` just enrolled. When panel `GET /policies/dev-a/lock-state`. Then `200` with exactly the keys `state, origin, since, desired` and the value `{"state":"NORMAL","origin":null,"since":null,"desired":"NORMAL"}`. | empty state; exact keys |
| TC-053 | FR-LOCK-016, FR-LOCK-017, UC-LOCK-007 | integration | Given clock T0. When a `LOCK` `schedule` is acked `ok` over HTTP at T0+5 s. Then lock-state `{"state":"LOCKED","origin":"SCHEDULE","since":T0+5000,"desired":…}`; an `UNLOCK` `manual` acked at T0+9 s gives `NORMAL`, `MANUAL`, `since` T0+9000. | `since` = ack time, not creation time |
| TC-054 | FR-LOCK-016, FR-LOCK-017 | integration | Given `LOCKED`/`SCHEDULE` since S. When a `LOCK` `manual` is acked later. Then `state` `LOCKED`, `origin` `MANUAL`, `since` still S. Repeat for `UNLOCK` over `NORMAL`. | `since` kept |
| TC-055 | FR-LOCK-016, UC-LOCK-007 | integration | Given `dev-a` with the connection open. When the device acks a `LOCK` over the connection. Then lock-state is `LOCKED`. | ack by WS |
| TC-056 | FR-LOCK-018 | integration | Given `state` `NORMAL`. When a `LOCK` is created, delivered (`sent`), acked `error`, acked `ok` again (repeat), acked with a malformed body (`400`), without header (`401`), unknown id (`404`), another device's id (`409`/`404` as defined). Then after each step lock-state `state`, `origin`, `since` are unchanged, except the first valid `ok`; `desired` is unaffected by acks. | every non-`ok` path |
| TC-057 | FR-LOCK-057, UC-LOCK-008 | integration | Given `NORMAL`. When a `LOCK` is created and not acked. Then `desired` `LOCKED`, `state` `NORMAL`; after the ack `ok`, `state` `LOCKED`. | desired vs real |
| TC-058 | FR-LOCK-019 | integration | Given `LOCK` L1 and `UNLOCK` U2 created later, both `sent`. When U2 is acked `ok`, then L1 acked `ok`. Then L1 is `ok` but lock-state stays `NORMAL`/`MANUAL or SCHEDULE of U2`, `since` of U2's ack. Also with equal `created_at` the lower `id` is the earlier. | late ack |
| TC-059 | FR-LOCK-020 | integration | Given `dev-a` and `dev-b`. When `dev-a` acks its `LOCK`. Then `dev-b` lock-state is still `NORMAL`, `null`, `null`. | isolation |
| TC-060 | FR-LOCK-058 | integration | When `GET /policies/dev-gone/lock-state`. Then `404`. | unknown device |
| TC-061 | FR-LOCK-055, FR-LOCK-056 | integration | When `GET lock-state` for `dev-rev` with and without a header. Then `200`, identical bodies. | revoked; header ignored |

### Timezone and start-up

| TC | Covers | Level | Given / When / Then | Corners |
| --- | --- | --- | --- | --- |
| TC-062 | FR-LOCK-026, UC-LOCK-009 | integration | Given no `ATALAYA_TIMEZONE`. When a `22:00` schedule is evaluated (*clock*). Then it starts at 21:00 UTC in winter and 20:00 UTC in summer. | default zone |
| TC-063 | FR-LOCK-027, UC-LOCK-009 | integration | Given `ATALAYA_TIMEZONE=UTC`, then `America/New_York`. Then the `MON_NIGHT` `LOCK` is created at 22:00 UTC, then 22:00 New York (03:00 UTC Tue in winter). | other zones |
| TC-064 | FR-LOCK-028, UC-LOCK-009 | end-to-end (server) | Given the real binary. When `serve` runs with `ATALAYA_TIMEZONE` set to `Europe/Nowhere`, `Madrid`, `+01:00` and empty. Then each exits with a non-zero code, stderr names `ATALAYA_TIMEZONE` and the received value, and no port 8080/8081 is bound (a connection attempt is refused). `device add` and other CLI commands with the same bad value succeed. | each invalid form |
| TC-065 | FR-LOCK-029 | integration | Given `Europe/Madrid`, a daily schedule starting `02:30`, on the last Sunday of March (*clock*). Then the `LOCK` is created at the 03:00 local instant (01:00 UTC), not before. A daily schedule ending `02:30` on the last Sunday of October (02:30 occurs twice) ends at the first occurrence (00:30 UTC). | DST gap and overlap |

### Restart, deletion and listeners

| TC | Covers | Level | Given / When / Then | Corners |
| --- | --- | --- | --- | --- |
| TC-066 | FR-LOCK-034, UC-LOCK-010 | integration | Given a manual `UNLOCK` in force with a covering schedule, and the server reopened on the same database (new pool and app state) without any slot change in between. Then `desired` is still `NORMAL`, and the order still blocks the schedule `LOCK`. | order persisted |
| TC-067 | FR-LOCK-034, FR-LOCK-050, UC-LOCK-010 | integration | Given a manual `UNLOCK` in force, server stopped, the clock crosses a slot change, and the server starts. Then the order has ended and `desired` is the schedules' state; at most one `LOCK`/`UNLOCK` is created at start-up. | order ends while stopped |
| TC-068 | FR-LOCK-050, UC-LOCK-010 | integration | Given `MON_NIGHT` for `dev-a` and `dev-b`, last desired `NORMAL`, server stopped across Mon 22:00 and Tue 07:00 and again 22:00, restarted Tue 23:00. Then each device gets exactly one `LOCK` `schedule`. When stopped across a start and the end (net same state `NORMAL`), none is created. | at most one; none if equal |
| TC-069 | FR-LOCK-059, UC-LOCK-005 | integration | Given the command creation failing at a slot change (database made read-only at the tick, captured stderr). When the tick runs. Then stderr contains a message saying creation failed and the cause; the panel and device routes keep answering; once the database is writable and the clock is advanced 60 s, one tick creates the command exactly once. | retry |
| TC-070 | FR-LOCK-021 | integration | When the device router receives `GET` and `PUT /policies/dev-a/lock-schedules`, `POST /policies/dev-a/lock`, `POST /policies/dev-a/unlock`, `GET /policies/dev-a/lock-state`, each with `FP_A` and without a header. Then every one is `404`, and afterwards schedules, commands and lock-state are unchanged. | both header cases |
| TC-071 | FR-LOCK-022 | integration | When the panel router receives `GET /lock-schedules/dev-a` with `FP_A` and without. Then `404` in both. | |
| TC-072 | FR-LOCK-023, UC-LOCK-011 | integration | Given `dev-a` with schedules, a manual order, an acked `LOCK`, pending commands, and old enough to delete. When it is deleted through the panel and the clock crosses slot changes. Then all the tables with the device id (found by listing the schema) have zero rows, no commands are created for it, and after `device add dev-a` again the schedules are `[]`, lock-state is `{"state":"NORMAL","origin":null,"since":null,"desired":"NORMAL"}` and no manual order exists. | no leftovers; same id reused |
| TC-073 | FR-LOCK-024, UC-LOCK-001, UC-LOCK-004 | integration | Given the database made unusable. When `GET`/`PUT` lock-schedules, `POST lock`, `POST unlock`, `GET lock-state`. Then each answers `503`. | all routes |
| TC-074 | FR-LOCK-024 | integration | Given `dev-a` with `[NIGHT]`. When a failure is injected while the `PUT` writes its commands (a trigger on the commands table that aborts inserts). Then `503`, the schedules are still `[NIGHT]` and no `RELOAD_LOCK_SCHEDULES` exists (atomic). | no half PUT |
| TC-075 | FR-LOCK-024 | integration | Given a pending `LOCK`. When the insert of the new `UNLOCK` fails (trigger) during `POST unlock`. Then `503` and the `LOCK` is still pending and delivered to the device. | no half annul |
| TC-076 | FR-LOCK-024 | integration | Given a `sent` `LOCK`. When the lock-state update fails (trigger on that table) during an ack `ok`. Then `503`, the command is still `sent` and lock-state unchanged; after removing the trigger the same ack succeeds. | ack atomic |

### End-to-end flows (the real server)

| TC | Covers | Level | Given / When / Then | Corners |
| --- | --- | --- | --- | --- |
| TC-077 | FR-LOCK-001, FR-LOCK-002, FR-LOCK-004, FR-LOCK-005, FR-LOCK-010, FR-LOCK-014, FR-LOCK-052, FR-LOCK-056, FR-LOCK-016, FR-LOCK-054, UC-LOCK-001, UC-LOCK-002, UC-LOCK-003 | end-to-end (server) | Feature path 1 against the real binary on loopback ports: `GET` `[]`; lock-state is the empty state; `PUT` two disabled schedules → `200`; panel `GET` and device `GET` with `FP_A` return the same two; the device receives a single `RELOAD_LOCK_SCHEDULES` `sent` and no `LOCK`; ack `ok`; lock-state unchanged; `PUT` with `monday` → `400` and the schedules remain; the device gets an empty command list. | |
| TC-078 | FR-LOCK-045, FR-LOCK-049, FR-LOCK-016, FR-LOCK-017, FR-LOCK-055, FR-LOCK-057, UC-LOCK-006, UC-LOCK-007 | end-to-end (server) | Feature path 2: `PUT` `ALLDAY`; lock-state `NORMAL`/`LOCKED`; the device receives `RELOAD_LOCK_SCHEDULES` and `LOCK` `schedule`, acks both; lock-state `LOCKED`, `SCHEDULE`, `since` within the last 30 s, `desired` `LOCKED`. | |
| TC-079 | FR-LOCK-031, FR-LOCK-035, FR-LOCK-036, FR-LOCK-037, FR-LOCK-038, FR-LOCK-039, FR-LOCK-041, FR-LOCK-018, FR-LOCK-019, UC-LOCK-004, UC-LOCK-008 | end-to-end (server) | Feature path 3: manual `unlock` → `201`; lock-state `LOCKED`/`SCHEDULE`/`desired` `NORMAL`; repeat → `200` same id; `lock` → `201` new id; the device sees only the `LOCK`; ack of the annulled `UNLOCK` → `404`; ack `LOCK` → `LOCKED`, `MANUAL`, same `since`; `unlock` + ack → `NORMAL`, `MANUAL`, later `since`, `desired` `NORMAL`; the device then gets an empty list. | avoid crossing 00:00 / 12:00 Madrid |
| TC-080 | FR-LOCK-033, FR-LOCK-049, FR-LOCK-052, FR-LOCK-045, UC-LOCK-006 | end-to-end (server) | Feature path 4: after the manual order, `PUT` `ALLDAY` → `desired` `LOCKED`, the device gets `RELOAD_LOCK_SCHEDULES` + `LOCK` `schedule`; `PUT` `[]` → `desired` `NORMAL`, `RELOAD_LOCK_SCHEDULES` + `UNLOCK` `schedule`, device `GET` `[]`; lock-state `NORMAL`, `SCHEDULE`. | |

### Documentation

| TC | Covers | Level | Given / When / Then | Corners |
| --- | --- | --- | --- | --- |
| TC-081 | FR-LOCK-025 | integration | When `server/README.md` is read by a test that checks it. Then it contains each of: the five panel routes with `8081`, the device route with `8080`, `ATALAYA_TIMEZONE` with `Europe/Madrid`, `RELOAD_LOCK_SCHEDULES`, `reason`, `desired`, `MANUAL`, `SCHEDULE`, and the codes `200`, `201`, `400`, `401`, `404`, `503`; and none of its example fingerprints is a real one (all are the documented fake pattern). | doc presence is reviewed by a human too |

## Coverage matrix

| FR | Cases |
| --- | --- |
| FR-LOCK-001 | TC-001, TC-002, TC-004, TC-077 |
| FR-LOCK-002 | TC-002, TC-003, TC-005, TC-077 |
| FR-LOCK-003 | TC-001, TC-003 |
| FR-LOCK-004 | TC-002, TC-005, TC-077 |
| FR-LOCK-005 | TC-006, TC-007, TC-008, TC-077 |
| FR-LOCK-006 | TC-006, TC-009 |
| FR-LOCK-007 | TC-010 |
| FR-LOCK-008 | TC-011 |
| FR-LOCK-009 | TC-012 |
| FR-LOCK-010 | TC-013, TC-014, TC-077 |
| FR-LOCK-011 | TC-015 |
| FR-LOCK-012 | TC-016 |
| FR-LOCK-013 | TC-017, TC-018, TC-019 |
| FR-LOCK-014 | TC-017, TC-018, TC-019, TC-020, TC-077 |
| FR-LOCK-015 | TC-052 |
| FR-LOCK-016 | TC-050, TC-053, TC-054, TC-055, TC-077, TC-078 |
| FR-LOCK-017 | TC-053, TC-054, TC-078 |
| FR-LOCK-018 | TC-056, TC-079 |
| FR-LOCK-019 | TC-058, TC-079 |
| FR-LOCK-020 | TC-059 |
| FR-LOCK-021 | TC-070 |
| FR-LOCK-022 | TC-071 |
| FR-LOCK-023 | TC-072 |
| FR-LOCK-024 | TC-073, TC-074, TC-075, TC-076 |
| FR-LOCK-025 | TC-081 |
| FR-LOCK-026 | TC-035, TC-062 |
| FR-LOCK-027 | TC-063 |
| FR-LOCK-028 | TC-064 |
| FR-LOCK-029 | TC-065 |
| FR-LOCK-030 | TC-043, TC-052 |
| FR-LOCK-031 | TC-029, TC-079 |
| FR-LOCK-032 | TC-039, TC-040 |
| FR-LOCK-033 | TC-044, TC-048, TC-080 |
| FR-LOCK-034 | TC-066, TC-067 |
| FR-LOCK-035 | TC-021, TC-022, TC-079 |
| FR-LOCK-036 | TC-023, TC-079 |
| FR-LOCK-037 | TC-024, TC-079 |
| FR-LOCK-038 | TC-025, TC-026, TC-079 |
| FR-LOCK-039 | TC-027, TC-079 |
| FR-LOCK-040 | TC-028 |
| FR-LOCK-041 | TC-029, TC-079 |
| FR-LOCK-042 | TC-030 |
| FR-LOCK-043 | TC-031 |
| FR-LOCK-044 | TC-032 |
| FR-LOCK-045 | TC-023, TC-033, TC-034, TC-036, TC-043, TC-047, TC-078, TC-080 |
| FR-LOCK-046 | TC-033, TC-034 |
| FR-LOCK-047 | TC-037, TC-038, TC-039 |
| FR-LOCK-048 | TC-041, TC-042 |
| FR-LOCK-049 | TC-044, TC-045, TC-046, TC-078, TC-080 |
| FR-LOCK-050 | TC-067, TC-068 |
| FR-LOCK-051 | TC-051 |
| FR-LOCK-052 | TC-018, TC-049, TC-077, TC-080 |
| FR-LOCK-053 | TC-049 |
| FR-LOCK-054 | TC-009, TC-050, TC-077 |
| FR-LOCK-055 | TC-052, TC-061, TC-078 |
| FR-LOCK-056 | TC-052, TC-061, TC-077 |
| FR-LOCK-057 | TC-057, TC-078 |
| FR-LOCK-058 | TC-060 |
| FR-LOCK-059 | TC-069 |
