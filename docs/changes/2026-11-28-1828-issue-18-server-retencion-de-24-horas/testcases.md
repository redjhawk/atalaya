# Test cases: retención de fixes y muestras (#18)

Specification: `docs/specifications/retention/functional.md`. Use cases: `docs/use-cases/retention/`.

## Conventions

- **Controlled clock**: in every purge case the test owns the server clock (FR-RETENTION-011). `T` is the clock value
  the test sets, `T = 1768046400000` (2026-01-10T12:00:00Z, Unix ms). Times such as `T − 24h1m` are literals the test
  writes: `T − 24h1m = 1767959940000`, `T − 23h59m = 1767960060000`, `T − 24h = 1767960000000`. No case sleeps or waits
  for wall-clock time to pass; advancing the clock is the test's act.
- **Devices** are enrolled through the CLI (`device add`) with fake ids and fake fingerprints (`hex64('a')`,
  `hex64('b')`). Fixes and samples are stored through `POST /telemetry/{device}` on the device API; they are read back
  only through the panel: `GET /locations/{device}?from=&to=` (range), `GET /locations/{device}/latest` (last fix
  received) and `GET /status/{device}` (last contact and latest sample). Commands are read through
  `GET /commands/{device}` on the device API and `POST /locations/{device}/refresh` on the panel.
- **Levels**: *unit* calls a public function of the crate (configuration); *integration* runs the real routers, the
  real purge and a temporary SQLite database in process, or the real `atalaya-server` binary as a process; *e2e* is
  not needed: the panel map draws exactly what the range query returns, already covered by the map's own cases.
- A **purge failure** is injected at the database boundary (a trigger that aborts every `DELETE` on fixes), the same
  fault style the existing tests use.

## Cases

### TC-001 Default retention deletes older than 24 h and keeps younger

- Covers: FR-RETENTION-001, FR-RETENTION-005, FR-RETENTION-011; UC-RETENTION-001 (main flow).
- Level: integration (in process).
- Given a server configured without `ATALAYA_RETENTION_HOURS`, an enrolled device `dev-1`, and stored fixes `f-old`
  (`ts = T − 24h1m`) and `f-new` (`ts = T − 23h59m`) and samples `s-old` (`ts = T − 24h1m`, battery 40) and `s-new`
  (`ts = T − 23h59m`, battery 80).
- When the clock reads `T` and a purge runs.
- Then the range query over `[T − 48h, T + 1h)` returns exactly one fix, `f-new`; `GET /status/dev-1` returns the
  sample with `ts = T − 23h59m` and battery level 80.
- Corners: fixes and samples are both purged in the same purge; a sample older than the newest kept one does not
  survive because it is not the latest.

### TC-002 Age exactly equal to the retention is kept; future ts is kept until it ages

- Covers: FR-RETENTION-001, FR-RETENTION-011; UC-RETENTION-001 (step 4).
- Level: integration (in process).
- Given default retention, device `dev-1` with fix `f-edge` and sample `s-edge` at `ts = T − 24h`, and fix `f-future`
  at `ts = T + 2h`.
- When the clock reads `T` and a purge runs.
- Then the range query over `[T − 48h, T + 48h)` returns `f-edge` and `f-future`, and the status shows the sample with
  `ts = T − 24h`.
- And when the clock is set to `T + 26h1m` and a purge runs, the same range query returns no fix and `f-future` is
  gone (its age is then 24h1m).
- Corners: boundary (strictly greater), negative age, a later purge deletes what an earlier one kept.

### TC-003 Purge covers every device, revoked ones included

- Covers: FR-RETENTION-001; UC-RETENTION-001 (A3).
- Level: integration (in process).
- Given devices `dev-1` and `dev-2`, each with one fix at `ts = T − 30h` and one at `ts = T − 1h`; then `dev-2` is
  revoked through the CLI.
- When the clock reads `T` and a purge runs.
- Then the range query over `[T − 48h, T + 1h)` returns only the `T − 1h` fix for `dev-1` and only the `T − 1h` fix
  for `dev-2`.
- Corners: several devices in one purge, a revoked device.

### TC-004 Purge keeps enrolment, last contact and commands in every state

- Covers: FR-RETENTION-002; UC-RETENTION-001 (step 5, A2), UC-RETENTION-002 (step 4).
- Level: integration (in process).
- Given device `dev-1` whose only fix and sample have `ts = T − 30h`, whose last contact is `L` (read from
  `GET /status/dev-1` before the purge), and four commands: one `pending`, one `sent`, one `ok`, one `error`.
- When the clock reads `T` and a purge runs.
- Then `GET /status/dev-1` returns `last_contact = L` and `sample = null`; `GET /locations/dev-1/latest` returns
  `{"fix": null}`; the range query over `[T − 48h, T + 1h)` returns an empty list; `GET /commands/dev-1` returns the
  same body as before the purge; `POST /locations/dev-1/refresh` returns the id of the same pending command as before;
  an ack repeated for the `ok` and for the `error` command gets the same answer as before the purge; and a new batch
  from `dev-1` with its fingerprint is accepted (200), so its enrolment is intact.
- Corners: device left with no fixes or samples (empty states), all four command states.

### TC-005 Nothing to delete changes nothing

- Covers: FR-RETENTION-001; UC-RETENTION-001 (A1), UC-RETENTION-002 (A1).
- Level: integration (in process).
- Given an empty database, and separately a device whose fixes and samples all have `ts = T − 1h`.
- When the clock reads `T` and a purge runs, twice in a row.
- Then the purges succeed with no error output; on the empty database every panel query for an unknown device keeps
  its previous answer; for the device, the range query, the latest fix and the status return the same bodies as
  before the purges.
- Corners: empty database, repeated purge (idempotent).

### TC-006 Periodic purge runs without any request

- Covers: FR-RETENTION-004, FR-RETENTION-011; UC-RETENTION-001 (steps 1, 7).
- Level: integration (in process, `Server::run` with the controlled clock).
- Given a running server with default retention, started at clock `T`, and fix `f-1` stored with `ts = T − 23h30m`,
  visible in the range query over `[T − 48h, T + 1h)`.
- When, with no request in between, the test advances the clock by 1h30m (to `T + 1h30m`, age 25h).
- Then the range query over the same interval returns an empty list.
- Corners: no request triggers the purge; the interval is not longer than one hour.

### TC-007 The periodic purge keeps repeating

- Covers: FR-RETENTION-004, FR-RETENTION-011; UC-RETENTION-001 (step 7).
- Level: integration (in process, `Server::run` with the controlled clock).
- Given the running server of TC-006 after its purge, and a new fix `f-2` stored with `ts = T + 1h30m − 23h30m`.
- When the clock advances another 1h30m.
- Then the range query no longer returns `f-2`.
- Corners: repeated cycles; a fix stored between purges.

### TC-008 Startup purge runs before the first request

- Covers: FR-RETENTION-003, FR-RETENTION-001, FR-RETENTION-002; UC-RETENTION-002 (main flow).
- Level: integration (in process: bind and run the server on a database left by a previous run).
- Given a database, written by a server run that stopped, holding for `dev-1` a fix and a sample at `ts = T − 1h`
  received first, then a fix and a sample at `ts = T − 30h` received last, last contact `L`, and one pending command.
- When the server starts again with the clock at `T` and its first requests are, on the panel, the range query over
  `[T − 48h, T + 1h)`, `GET /locations/dev-1/latest` and `GET /status/dev-1`.
- Then the range query returns only the `T − 1h` fix; the latest fix is the `T − 1h` fix (the `T − 30h` one, received
  last, is gone); the status returns the `T − 1h` sample and `last_contact = L`; `GET /commands/dev-1` still lists the
  pending command.
- Corners: data that expired while the server was down; the expired fix was the last received; first request after
  start.

### TC-009 Feature path: restart with default retention, then with 2 hours

- Covers: FR-RETENTION-003, FR-RETENTION-005, FR-RETENTION-006; UC-RETENTION-002, UC-RETENTION-003.
- Level: integration (the `atalaya-server` binary as a process, real clock).
- Given the binary started without `ATALAYA_RETENTION_HOURS`, and `dev-1` sends one batch with a fix and a sample
  taken 30 h ago and a fix and a sample taken 1 h ago (relative to the real clock), getting a 200 that lists the four
  ids.
- When the server is stopped and started again with the same database and configuration.
- Then the range query over the last 48 h returns only the fix taken 1 h ago, and the status returns the sample taken
  1 h ago.
- And, second flow: with `ATALAYA_RETENTION_HOURS=2`, a batch with fixes taken 3 h and 1 h ago, then a restart: the
  range query returns only the fix taken 1 h ago.
- Corners: process restart; the configured value reaches the running binary.

### TC-010 Retention defaults to 24 hours

- Covers: FR-RETENTION-005; UC-RETENTION-003 (A1).
- Level: unit (`Config::from_lookup`).
- Given a lookup where `ATALAYA_RETENTION_HOURS` is unset.
- When the configuration is read.
- Then the retention is 24 hours.

### TC-011 Valid retention values are taken in hours

- Covers: FR-RETENTION-006; UC-RETENTION-003 (main flow, A2).
- Level: unit (`Config::from_lookup`).
- Given `ATALAYA_RETENTION_HOURS` set to each of `1`, `2`, `24`, `87600`.
- When the configuration is read.
- Then the retention is 1, 2, 24 and 87600 hours respectively.
- Corners: lower and upper bounds.

### TC-012 Configured retention of 2 hours sets the purge boundary

- Covers: FR-RETENTION-006, FR-RETENTION-001; UC-RETENTION-003 (step 4).
- Level: integration (in process).
- Given a server with `ATALAYA_RETENTION_HOURS=2`, fixes at `ts = T − 2h1m` and `T − 1h59m`, and samples at the same
  two `ts`.
- When the clock reads `T` and a purge runs.
- Then the range query over `[T − 4h, T + 1h)` returns only the `T − 1h59m` fix, and the status shows the sample with
  `ts = T − 1h59m`.

### TC-013 Invalid retention values are rejected by the configuration

- Covers: FR-RETENTION-007; UC-RETENTION-003 (E1).
- Level: unit (`Config::from_lookup`).
- Given `ATALAYA_RETENTION_HOURS` set to each of `0`, `-1`, `+5`, `1.5`, `abc`, ` 5`, `5 `, `87601`, `` (empty) and
  `99999999999999999999` (overflows every integer type).
- When the configuration is read.
- Then it is an error whose message contains `ATALAYA_RETENTION_HOURS` and the received value (for example `"0"`,
  `"-1"`, `" 5"`, `""`).
- Corners: empty, sign, decimal, spaces, zero, above the maximum, overflow.

### TC-014 The binary does not start with an invalid retention

- Covers: FR-RETENTION-007; UC-RETENTION-003 (E1), UC-RETENTION-002 (E2).
- Level: integration (the binary as a process).
- Given an existing database holding a fix taken 30 h ago, free ports for both listeners, and
  `ATALAYA_RETENTION_HOURS=0`.
- When the binary is started.
- Then it exits with a non-zero status; its standard error names `ATALAYA_RETENTION_HOURS` and `"0"`; a TCP connection
  to either configured port is refused; and reading the database afterwards (through a panel router in process, which
  never purges) still returns the fix taken 30 h ago.
- And with `ATALAYA_RETENTION_HOURS=87600` the binary starts and `GET /healthz` answers 200 on both listeners.
- Corners: no listener opened, no purge made, upper bound accepted.

### TC-015 Enrolment commands ignore the retention setting

- Covers: FR-RETENTION-007 (only the server reads the variable); UC-RETENTION-003 (A3).
- Level: integration (the binary as a process).
- Given a database holding, for `dev-1`, a fix taken 30 h ago, and `ATALAYA_RETENTION_HOURS=abc` and then `=1`.
- When the operator runs `device add dev-2 …`, `set-fingerprint dev-2 …` and `revoke dev-2` with each value.
- Then every command succeeds with its usual confirmation, and the panel router in process still returns the fix
  taken 30 h ago for `dev-1`.
- Corners: invalid value does not break the CLI; the CLI never purges.

### TC-016 A failed startup purge is reported and the server still serves

- Covers: FR-RETENTION-008; UC-RETENTION-002 (E1).
- Level: integration (the binary as a process).
- Given a database holding a fix taken 30 h ago and a fault that makes every delete of fixes fail.
- When the binary starts.
- Then its standard error has a line saying that the purge failed and why (the database error text); `GET /healthz`
  answers 200 on the device API and on the panel; the range query still returns the fix taken 30 h ago.
- Corners: failure on the first purge does not stop the listeners from opening.

### TC-017 A failed periodic purge is retried at the next one

- Covers: FR-RETENTION-008, FR-RETENTION-004, FR-RETENTION-011; UC-RETENTION-001 (E1), UC-RETENTION-004 (E1).
- Level: integration (in process, `Server::run` with the controlled clock).
- Given a running server, a fix with `ts = T − 30h` and the delete fault installed.
- When the clock advances one hour (a purge runs and fails), then the fault is removed and the clock advances one more
  hour.
- Then after the failed purge `GET /healthz` answers 200 on both listeners and the range query still returns the fix;
  after the next purge the range query returns an empty list.
- Corners: repeated failure does not stop the periodic task; recovery without restart.

### TC-018 No new HTTP route on either listener

- Covers: FR-RETENTION-009; UC-RETENTION-001 (postconditions).
- Level: integration (in process).
- Given the device router and the panel router.
- When `GET`, `POST` and `DELETE` are sent to `/purge`, `/retention`, `/purge/dev-1` and `/admin/purge` on each.
- Then every response is 404.
- And the route tables in `server/src/lib.rs` list the same routes as on the base branch (checked in review).

### TC-019 Re-sent old data is accepted, then purged, and can be stored again

- Covers: FR-RETENTION-001, FR-RETENTION-004; UC-RETENTION-004 (main flow, A1, A2).
- Level: integration (in process).
- Given default retention and the clock at `T`.
- When `dev-1` sends a batch with fix `f-old` (`ts = T − 30h`).
- Then the response is 200 and lists `f-old`; the range query over `[T − 48h, T + 1h)` returns `f-old` once.
- And when it sends the same batch again before any purge, the response is 200 listing `f-old` and the range query
  still returns `f-old` exactly once (A2).
- And after a purge the range query returns an empty list; when the same batch is sent again it gets 200 listing
  `f-old` and the range query returns `f-old` once; after the next purge it returns an empty list again (A1).
- Corners: data older than the retention on arrival, re-send before and after a purge.

### TC-020 The server README documents the retention

- Covers: FR-RETENTION-010; UC-RETENTION-003 (preconditions).
- Level: documentation check in review (no test code).
- Given `server/README.md` after the change.
- When it is read.
- Then it names `ATALAYA_RETENTION_HOURS` with default `24` and valid values 1 to 87600; says the age counts from each
  fix's and sample's `ts`; says fixes and samples are deleted and enrolment, last contact and commands are kept; says
  the purge runs at startup and then at most every hour; and no longer says received `id`s are recognised forever,
  only while their fix or sample has not been purged.

## Coverage

| Requirement | Cases |
| --- | --- |
| FR-RETENTION-001 | TC-001, TC-002, TC-003, TC-005, TC-008, TC-012, TC-019 |
| FR-RETENTION-002 | TC-004, TC-008 |
| FR-RETENTION-003 | TC-008, TC-009 |
| FR-RETENTION-004 | TC-006, TC-007, TC-017, TC-019 |
| FR-RETENTION-005 | TC-001, TC-009, TC-010 |
| FR-RETENTION-006 | TC-009, TC-011, TC-012 |
| FR-RETENTION-007 | TC-013, TC-014, TC-015 |
| FR-RETENTION-008 | TC-016, TC-017 |
| FR-RETENTION-009 | TC-018 |
| FR-RETENTION-010 | TC-020 |
| FR-RETENTION-011 | TC-001, TC-002, TC-006, TC-007, TC-017 |

| Use case | Cases |
| --- | --- |
| UC-RETENTION-001 | TC-001 to TC-007, TC-017, TC-018 |
| UC-RETENTION-002 | TC-004, TC-005, TC-008, TC-009, TC-014, TC-016 |
| UC-RETENTION-003 | TC-009 to TC-015, TC-020 |
| UC-RETENTION-004 | TC-017, TC-019 |
