# Test cases: purga de las ráfagas a los 30 días (#157)

Specification: `docs/specifications/burst-retention/functional.md`. Use cases: `docs/use-cases/burst-retention/`.
Builds on `retention` (the purge, #18/#80), `burst-intake` (#155) and `burst-panel` (#156).

## Conventions

- The test owns the purge clock (FR-BURSTRET-009, as FR-RETENTION-011): no case waits real time. `T = 1768046400000`
  (2026-01-10T12:00:00Z, Unix ms). The clock reads `T` unless a case says otherwise.
- Devices are enrolled through the CLI with fake ids and fingerprints (`dev-1`, `dev-2`, fake fingerprints). Bursts are
  registered with `POST /bursts/{device}` and files uploaded with `PUT /bursts/{device}/{burst}/{file}` through the device
  router; state is read back only through the panel: `GET /anti-theft/{device}/bursts`,
  `GET /anti-theft/{device}/bursts/{burst}/{file}` and the captures page. Files are filler bytes (e.g. `0x01 0x02 0x03`)
  and coordinates are obviously fake.
- "Raw store" means a direct query of the test database (a read-only check of the tables of bursts and burst files),
  used only for "no longer in the database" (FR-BURSTRET-002).
- "Three files" = the photo, audio and second photo files a burst accepts under `FR-BURST`; the case fixtures upload
  every file kind the intake allows.
- Literal times (Unix ms):

  | Time | Value |
  | --- | --- |
  | `T − 31d` (744h) | `1765368000000` |
  | `T − 720h1m` (30d 1min) | `1765454340000` |
  | `T − 720h` (30d) | `1765454400000` |
  | `T − 719h59m` | `1765454460000` |
  | `T − 29d` | `1765540800000` |
  | `T − 6d` | `1767528000000` |
  | `T − 1d` | `1767960000000` |
  | `T + 2h` | `1768053600000` |
  | `T + 722h` | `1770645600000` |
  | `T + 722h1m` | `1770645660000` |

## Cases

### TC-001 A 31-day burst with its files goes; a 29-day burst stays byte for byte

- Covers: FR-BURSTRET-001, FR-BURSTRET-002; UC-BURSTRET-001 (main flow, steps 3, 4, 6, 7).
- Level: integration (real database, real router and panel handlers, controlled clock).
- Given enrolled `dev-1` with burst `b-old` (`ts = T − 31d`) and burst `b-new` (`ts = T − 29d`), each with all its files
  uploaded (distinct filler bytes per file).
- When the clock reads `T` and a purge runs.
- Then `GET /anti-theft/dev-1/bursts` lists only `b-new`; every file of `b-old` answers `404`; every file of `b-new`
  answers `200` with exactly the bytes uploaded; the raw store has no row of `b-old` or of any of its files.
- Corners: just either side of the acceptance example; the kept burst is unchanged.

### TC-002 Boundary: 30d 1min is deleted, exactly 30d and 29d 23h59min stay, a future `ts` stays

- Covers: FR-BURSTRET-001; UC-BURSTRET-001 (A3, step 4).
- Level: integration.
- Given `dev-1` with bursts `b-over` (`ts = T − 720h1m`), `b-edge` (`ts = T − 720h`), `b-under` (`ts = T − 719h59m`) and
  `b-future` (`ts = T + 2h`), each with one file.
- When the clock reads `T` and a purge runs.
- Then the bursts query lists exactly `b-edge`, `b-under` and `b-future`; the file of `b-over` answers `404`; the files
  of the other three answer `200`.
- And when a purge runs with the clock at `T + 722h` (`b-future` is exactly 720h old) the query still lists
  `b-future`; with the clock at `T + 722h1m` (720h1m old) it no longer lists it and its file answers `404`.
- Corners: strictly-greater boundary at both sides, negative age, a later purge deletes what an earlier one kept.

### TC-003 Age counts from the burst `ts`, not from the fix `ts` or the reception time

- Covers: FR-BURSTRET-001; UC-BURSTRET-001 (step 2).
- Level: integration.
- Given `dev-1` with `b-a` (`ts = T − 31d`, fix `ts = T − 1d`, registered while the server clock read `T − 1d`) and
  `b-b` (`ts = T − 29d`, fix `ts = T − 31d`, registered at clock `T`).
- When the clock reads `T` and a purge runs.
- Then the bursts query lists only `b-b`, with its fix as sent (`ts = 1765368000000`); `b-a` is gone with its files.
- Corners: the three possible time sources disagree.

### TC-004 A burst with no files or with only some files is deleted like any other

- Covers: FR-BURSTRET-001; UC-BURSTRET-001 (step 3).
- Level: integration.
- Given `dev-1` with three bursts at `ts = T − 31d`: `b-none` (no file uploaded), `b-some` (one file) and `b-all`
  (every file), plus `b-keep` (`ts = T − 29d`, no file).
- When a purge runs at `T`.
- Then the bursts query lists only `b-keep` (still with no files); the raw store has no row of the other three nor of
  any of their files.
- Corners: empty and partial bursts; a kept burst with no files stays.

### TC-005 The purge covers every device, revoked ones included

- Covers: FR-BURSTRET-001; UC-BURSTRET-001 (A4).
- Level: integration.
- Given `dev-1` (active) and `dev-2` (revoked through the CLI), each with an old burst (`ts = T − 31d`, with files) and
  a recent one (`ts = T − 29d`, with files).
- When a purge runs at `T`.
- Then, for both devices, the bursts query lists only the recent burst, the files of the old burst answer `404` and
  those of the recent one answer `200` with the same bytes.
- Corners: revoked device; two devices in the same purge; same burst ids in different devices only affect their own
  device (use the same id `b-1` in both: each is judged by its own `ts`).

### TC-006 The purge changes nothing else

- Covers: FR-BURSTRET-003; UC-BURSTRET-001 (step 5).
- Level: integration (real database).
- Given `dev-1` with an old burst (`ts = T − 31d`), a recent burst, and data of every other kind: enrolment and last
  contact, a queued command, an anti-theft activation with its events, alert numbers with their results, an alarm,
  device info (status sample from `T − 6d`), a call policy with agenda contacts, lock schedules, and a fix at
  `T − 6d`.
- When a purge runs at `T` with the default retention.
- Then a snapshot of every table other than the bursts and burst files (rows read through the raw store) is identical
  before and after, except what the fixes/samples retention rules delete; the 6-day fix and sample are still returned
  by `GET /locations/dev-1?from=&to=` and `GET /status/dev-1`; the activation, its events, the numbers and results, the
  alarm, call policy, agenda and schedules are still returned by their panel routes.
- Corners: the burst fix is not a trace fix (FR-BURST-007): the old burst's fix does not appear in the locations
  query before or after, and a trace fix with the same `ts` is unaffected.

### TC-007 `ATALAYA_RETENTION_HOURS` does not change the burst retention

- Covers: FR-BURSTRET-005; UC-BURSTRET-001 (A5).
- Level: integration.
- Given the configuration `ATALAYA_RETENTION_HOURS=24` and `dev-1` with bursts `b-29` (`ts = T − 29d`) and `b-31`
  (`ts = T − 31d`), and a fix at `T − 30h`.
- When a purge runs at `T`.
- Then the bursts query lists only `b-29` with its files; the 30-hour fix is gone (fixes follow the variable).
- And the same two bursts give the same result with the variable absent and with `ATALAYA_RETENTION_HOURS=87600`.
- Corners: shortest typical, default (absent) and largest valid values.

### TC-008 Startup purge: first panel request no longer returns old bursts

- Covers: FR-BURSTRET-004; UC-BURSTRET-002.
- Level: integration (the server started in process on both listeners, over TCP, controlled clock).
- Given a database holding `dev-1` bursts `b-old` (`ts = T − 31d`, files) and `b-new` (`ts = T − 29d`, files) stored
  while the server was stopped.
- When the server starts with the clock at `T` and the first request is `GET /anti-theft/dev-1/bursts` on the panel.
- Then the response lists only `b-new`; a file of `b-old` answers `404`; the file of `b-new` answers `200`.
- And with no old bursts (A1) the first query returns the same bursts that were stored.
- Corners: nothing is served before the purge; empty-purge variant.

### TC-009 Periodic purge deletes a burst that ages past 30 days, within one hour

- Covers: FR-BURSTRET-004; UC-BURSTRET-001 (step 1), UC-BURSTRET-003 (step 4).
- Level: integration (running server, controlled clock and purge ticks).
- Given a running server (clock at `T`) with `dev-1` burst `b-1` of `ts = T − 719h59m` (kept at startup) with a file.
- When the clock advances to `T + 2m` (burst is 720h1m old) and the periodic purge runs.
- Then the bursts query no longer lists `b-1` and its file answers `404`; before that purge it was still listed.
- Corners: no real waiting; the burst deleted by the periodic, not the startup, purge.

### TC-010 A 31-day burst is accepted and listed until the next purge

- Covers: FR-BURSTRET-004, FR-BURSTRET-001; UC-BURSTRET-003 (main flow).
- Level: integration (device and panel routers).
- Given enrolled `dev-1` and no purge since.
- When the device registers `b-late` with `ts = T − 31d` (`POST` returns `2xx` as for any burst), uploads a file
  (`2xx`), and the panel lists the bursts; then a purge runs at `T`.
- Then before the purge the query lists `b-late` and serves its file with the uploaded bytes; after it, the query is
  `{"bursts": []}` and the file answers `404`.
- Corners: late registration is not rejected.

### TC-011 A purged burst id can be registered again; uploading to it unregistered gives 404

- Covers: FR-BURSTRET-001, FR-BURSTRET-002; UC-BURSTRET-003 (A1, A2).
- Level: integration.
- Given `b-1` of `dev-1` with `ts = T − 31d` and a file, purged at `T`.
- When the device uploads a file to `b-1` before re-registering.
- Then the response is `404` and nothing is stored.
- And when it registers `b-1` again with `ts = T − 1d`, the query lists `b-1` without files; and when it registers `b-1`
  again with `ts = T − 31d` and a purge runs, the burst is deleted again.
- Corners: re-registration is a new burst; repeated purge of the same id.

### TC-012 Empty state after the purge

- Covers: FR-BURSTRET-002; UC-BURSTRET-001 (A1, A2).
- Level: integration (panel page and query).
- Given `dev-1` with only one burst, `ts = T − 31d`, and `dev-2` with a burst `ts = T − 1d`.
- When a purge runs at `T`.
- Then `GET /anti-theft/dev-1/bursts` returns `{"bursts": []}` and the captures page of `dev-1` shows
  «Sin capturas registradas» and no photo or audio element; `dev-2` still lists its burst.
- And a purge with no old bursts (nothing to delete) leaves the listing and the rest of the database identical.
- Corners: nothing-to-delete purge; device left without bursts.

### TC-013 A failing purge keeps the server up, logs why, and the next purge retries

- Covers: FR-BURSTRET-006; UC-BURSTRET-004 (main flow), UC-BURSTRET-002 (error flow).
- Level: integration (running server; deletes of bursts forced to fail in the test database, e.g. a trigger that raises
  an error, error output captured).
- Given a database with `dev-1` bursts `b-old` (`ts = T − 31d`, files) and `b-new`, with deletes of bursts failing, and
  the server started (the startup purge fails).
- When `GET /healthz` is sent to both listeners, then a periodic purge runs (still failing), then the failure is removed
  and the next periodic purge runs.
- Then `GET /healthz` answers `200` on both listeners after the startup failure and after the periodic failure; the error
  output contains a line saying the purge failed and the database error text, once per failed purge; while failing,
  the query still lists `b-old` and `b-new`; after the retry the query lists only `b-new`.
- Corners: failure at startup; failure while running; recovery on the next purge.

### TC-014 A purge that fails midway leaves no burst with partial files

- Covers: FR-BURSTRET-006; UC-BURSTRET-004 (A1).
- Level: integration (real database).
- Given `dev-1` with three old bursts, each with all files, and an injected failure that triggers after the files of the
  first burst are deleted (e.g. the delete of the second burst's rows raises).
- When a purge runs at `T`.
- Then, for every old burst, the raw store holds either all its files and its row, or none of them; with the failure
  above, all three are still present with the original bytes (the purge is atomic), and `GET .../bursts` lists the
  three with all their files.
- Corners: error between deleting files and the burst; no half-deleted burst.

### TC-015 No HTTP route is added on either listener

- Covers: FR-BURSTRET-007; UC-BURSTRET-001 (postconditions), UC-BURSTRET-004 (postconditions).
- Level: integration (both routers, in process).
- Given the device router and the panel router of the server, enrolled `dev-1`, and a valid session on the panel.
- When requests are sent for purge-like paths (`POST /purge`, `POST /bursts/dev-1/purge`, `DELETE /bursts/dev-1/b-1`,
  `DELETE /anti-theft/dev-1/bursts/b-1`, `POST /retention`) on both listeners with every method of the set
  {GET, POST, PUT, DELETE}.
- Then every response is `404` or `405` (as the unknown paths answered before the change), and a burst stays after
  these requests. The route inventory test of the server (`server/tests/routes.rs`) lists the same routes as before.
- Corners: both listeners; delete methods.

### TC-016 `server/README.md` documents the 30-day burst retention

- Covers: FR-BURSTRET-008; UC-BURSTRET-001.
- Level: documentation check (a test reading `server/README.md`) and review.
- Given `server/README.md` after the change.
- When it is read.
- Then it says that the purge deletes the bursts older than 30 days with all their files, that the age counts from the
  burst `ts`, that the 30 days are not configurable and do not depend on `ATALAYA_RETENTION_HOURS`, and when the purge
  runs (at startup and at most an hour apart); no sentence still says that bursts are kept until the device is deleted
  (the old wording is absent).
- Corners: the old statement is removed, not only supplemented.

### TC-017 The burst-retention tests control the clock and use fake values

- Covers: FR-BURSTRET-009.
- Level: review of the test files plus a convention check.
- Given the tests of this change (`server/tests/burst_retention*.rs`).
- When they are read and run.
- Then none sleeps for the retention period or reads the real clock to decide age (the purge clock is injected, as in
  `retention.rs`); ids are `dev-N` / `b-…`, fingerprints are fake, coordinates are obviously fake and files are filler
  bytes; the whole suite runs without waiting for real time.
- Corners: no real credentials or locations.

### TC-018 Feature path: the binary purges old bursts at startup and keeps recent ones

- Covers: FR-BURSTRET-004, FR-BURSTRET-001, FR-BURSTRET-002, FR-BURSTRET-005; UC-BURSTRET-002, UC-BURSTRET-001.
- Level: integration (the `atalaya-server` binary as a process, real clock).
- Given the binary started with a temporary database and no `ATALAYA_RETENTION_HOURS`, `dev-1` enrolled by the CLI,
  and bursts registered with `ts = now − 31d` and `ts = now − 29d`, each with one file.
- When the server is stopped and started again with the same database, and the panel is queried.
- Then `GET /anti-theft/dev-1/bursts` lists only the 29-day burst with its file bytes as uploaded; the file of the 31-day
  burst answers `404`.
- And, second flow, restarted with `ATALAYA_RETENTION_HOURS=1`, the same result holds: the 29-day burst stays.
- Corners: process restart; real clock with day-sized margins; variable does not shorten the burst retention.

## Coverage

| Requirement | Cases |
| --- | --- |
| FR-BURSTRET-001 | TC-001, TC-002, TC-003, TC-004, TC-005, TC-010, TC-011, TC-018 |
| FR-BURSTRET-002 | TC-001, TC-011, TC-012, TC-018 |
| FR-BURSTRET-003 | TC-006 |
| FR-BURSTRET-004 | TC-008, TC-009, TC-010, TC-018 |
| FR-BURSTRET-005 | TC-007, TC-018 |
| FR-BURSTRET-006 | TC-013, TC-014 |
| FR-BURSTRET-007 | TC-015 |
| FR-BURSTRET-008 | TC-016 |
| FR-BURSTRET-009 | TC-017 (and the conventions used by every case) |

| Use case | Cases |
| --- | --- |
| UC-BURSTRET-001 | TC-001 to TC-007, TC-009, TC-012, TC-015, TC-016, TC-018 |
| UC-BURSTRET-002 | TC-008, TC-013, TC-018 |
| UC-BURSTRET-003 | TC-009, TC-010, TC-011 |
| UC-BURSTRET-004 | TC-013, TC-014, TC-015 |

| Acceptance criterion (spec) | Cases |
| --- | --- |
| 1 | TC-001 |
| 2 | TC-002 |
| 3 | TC-003 |
| 4 | TC-004 |
| 5 | TC-005 |
| 6 | TC-006 |
| 7 | TC-007 |
| 8 | TC-008 |
| 9 | TC-011 |
| 10 | TC-013, TC-014 |
| 11 | TC-015, TC-016 |
