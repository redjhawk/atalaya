# Test cases: retención de 7 días por defecto (#80)

Specification: `docs/specifications/retention/functional.md`. Use cases: `docs/use-cases/retention/`. This change
extends the retention catalogue of #18 (`docs/changes/2026-11-28-1828-issue-18-server-retencion-de-24-horas/testcases.md`)
and keeps its IDs: TC-001, TC-002, TC-009, TC-010 and TC-020 are redefined below; TC-021 and TC-022 are new; the other
cases of #18 keep their definition, some with the retention now set explicitly (see "Cases of #18 pinned to 24 hours").

## Conventions

- Same as #18: the test owns the purge clock (FR-RETENTION-011); `T = 1768046400000` (2026-01-10T12:00:00Z, Unix ms);
  devices are enrolled through the CLI with fake ids and fingerprints; data is stored through
  `POST /telemetry/{device}` and read back only through the panel (`GET /locations/{device}?from=&to=`,
  `GET /locations/{device}/latest`, `GET /status/{device}`).
- Literal times used below (Unix ms):

  | Time | Value |
  | --- | --- |
  | `T − 240h` (10 days) | `1767182400000` |
  | `T − 192h` (8 days) | `1767355200000` |
  | `T − 169h` | `1767438000000` |
  | `T − 168h` | `1767441600000` |
  | `T − 167h` | `1767445200000` |
  | `T − 144h` (6 days) | `1767528000000` |
  | `T − 48h` | `1767873600000` |
  | `T − 24h1m` | `1767959940000` |
  | `T − 23h59m` | `1767960060000` |
  | `T + 1h` | `1768050000000` |
  | `T + 2h` | `1768053600000` |
  | `T + 48h` | `1768219200000` |
  | `T + 170h1m` | `1768658460000` |

- "Without the variable" means the configuration lookup, or the process environment, has no
  `ATALAYA_RETENTION_HOURS` at all.

## Cases

### TC-001 Default retention deletes older than 168 h and keeps younger (redefined)

- Covers: FR-RETENTION-005, FR-RETENTION-001, FR-RETENTION-011; UC-RETENTION-001 (main flow), UC-RETENTION-003 (A1).
- Level: integration (in process).
- Given a configuration without `ATALAYA_RETENTION_HOURS`, enrolled device `dev-1`, and stored fixes `f-old`
  (`ts = T − 169h`) and `f-new` (`ts = T − 167h`) and samples `s-old` (`ts = T − 169h`, battery 40) and `s-new`
  (`ts = T − 167h`, battery 80).
- When the clock reads `T` and a purge runs.
- Then the range query over `[T − 240h, T + 1h)` returns exactly one fix, with `ts = 1767445200000`;
  `GET /status/dev-1` returns the sample with `ts = 1767445200000` and battery level 80.
- Corners: just over and just under the new default; fixes and samples in the same purge.

### TC-002 Age exactly 168 h is kept by default; a future `ts` is kept until it ages (redefined)

- Covers: FR-RETENTION-005, FR-RETENTION-001, FR-RETENTION-011; UC-RETENTION-001 (step 4).
- Level: integration (in process).
- Given a configuration without the variable, `dev-1` with fix `f-edge` and sample `s-edge` at `ts = T − 168h`, and
  fix `f-future` at `ts = T + 2h`.
- When the clock reads `T` and a purge runs.
- Then the range query over `[T − 240h, T + 48h)` returns the fixes with `ts` `1767441600000` and `1768053600000`, and
  the status shows the sample with `ts = 1767441600000`.
- And when a purge runs with the clock at `T + 170h1m` (`f-future` is then 168h1m old), the same range query returns
  an empty list.
- Corners: boundary (strictly greater) at the default, negative age, a later purge deletes what an earlier one kept.

### TC-021 By default a 6-day-old fix and sample stay, an 8-day-old ones go (new)

- Covers: FR-RETENTION-005, FR-RETENTION-001; UC-RETENTION-003 (A1).
- Level: integration (in process).
- Given a configuration without the variable, enrolled devices `dev-1` and `dev-2`; `dev-1` has fixes `f-6d`
  (`ts = T − 144h`) and `f-8d` (`ts = T − 192h`) and only one sample, `s-6d` (`ts = T − 144h`, battery 60); `dev-2` has
  only one sample, `s-8d` (`ts = T − 192h`, battery 30).
- When the clock reads `T` and a purge runs.
- Then the range query of `dev-1` over `[T − 240h, T + 1h)` returns exactly one fix, with `ts = 1767528000000`;
  `GET /status/dev-1` returns the sample with `ts = 1767528000000` and battery level 60; `GET /status/dev-2` returns
  `"sample": null`.
- Corners: a device left with no sample (empty state), the example values of the requirement.

### TC-022 `ATALAYA_RETENTION_HOURS=24` behaves as the old default (new)

- Covers: FR-RETENTION-006, FR-RETENTION-001; UC-RETENTION-003 (main flow, step 4).
- Level: integration (in process).
- Given `ATALAYA_RETENTION_HOURS=24`, `dev-1` with fixes at `ts = T − 24h1m` and `T − 23h59m` and samples at the same
  two `ts` (battery 40 and 80).
- When the clock reads `T` and a purge runs.
- Then the range query over `[T − 48h, T + 1h)` returns exactly one fix, with `ts = 1767960060000`, and the status
  shows the sample with `ts = 1767960060000` and battery level 80.
- Corners: the explicit value overrides the default; same boundary as before this change.

### TC-009 Feature path: the binary keeps a 3-day-old fix by default; 2 hours still applies (redefined)

- Covers: FR-RETENTION-005, FR-RETENTION-003, FR-RETENTION-006; UC-RETENTION-002, UC-RETENTION-003 (A1).
- Level: integration (the `atalaya-server` binary as a process, real clock).
- Given the binary started without `ATALAYA_RETENTION_HOURS`, and `dev-1` sends one batch with a fix and a sample taken
  169 h ago and a fix and a sample taken 72 h (3 days) ago, relative to the real clock `now`, getting a 200 that lists
  the four ids.
- When the server is stopped and started again with the same database and configuration (startup purge).
- Then the range query over the last 10 days (`[now − 240h, now + 1h)`) returns exactly one fix, the one with
  `ts = now − 72h`; the range query over the UTC calendar day that contains `now − 72h` returns that same single fix
  with its `lat`, `lon` and `ts` as sent; the status returns the sample with `ts = now − 72h`.
- And, second flow unchanged from #18: with `ATALAYA_RETENTION_HOURS=2`, a batch with fixes taken 3 h and 1 h ago, then
  a restart: the range query returns only the fix taken 1 h ago.
- Corners: process restart; the default reaches the running binary; a fix older than the old 24 h default survives.

### TC-010 Retention defaults to 168 hours (redefined)

- Covers: FR-RETENTION-005; UC-RETENTION-003 (A1).
- Level: unit (`Config::from_lookup`).
- Given a lookup where `ATALAYA_RETENTION_HOURS` is unset.
- When the configuration is read.
- Then the retention is 604800 seconds (168 hours).

### TC-020 The server README documents the 7-day default (redefined)

- Covers: FR-RETENTION-010; UC-RETENTION-003 (preconditions).
- Level: documentation check (a test reading `server/README.md`) and review.
- Given `server/README.md` after the change.
- When it is read.
- Then it names `ATALAYA_RETENTION_HOURS` with default `168` (7 days) and valid values 1 to 87600; the row of the
  variable does not give `24` as its default, and no sentence says the default retention is 24 hours. The rest of the
  #18 definition still holds (age from `ts`, what is deleted and kept, when the purge runs, `id`s recognised only while
  not purged).

## Cases of #18 pinned to 24 hours

These cases prove other requirements with ages of 23–30 hours that only exceed the old default. They now set
`ATALAYA_RETENTION_HOURS=24` explicitly (in the configuration lookup, the `RunningServer` environment or the binary
environment) and keep every other Given, When and Then, literals included, of the #18 catalogue. Without the pin they
would keep the data and prove nothing.

| Case | Covers (unchanged) | Where the pin goes |
| --- | --- | --- |
| TC-003 | FR-RETENTION-001 | the purge configuration |
| TC-004 | FR-RETENTION-002 | the purge configuration |
| TC-006 | FR-RETENTION-004, FR-RETENTION-011 | the running server's environment |
| TC-007 | FR-RETENTION-004, FR-RETENTION-011 | the running server's environment |
| TC-008 | FR-RETENTION-003, FR-RETENTION-001, FR-RETENTION-002 | the restarted server's environment |
| TC-016 | FR-RETENTION-008 | the binary's environment |
| TC-017 | FR-RETENTION-008, FR-RETENTION-004, FR-RETENTION-011 | the running server's environment |
| TC-019 | FR-RETENTION-001, FR-RETENTION-004 | the purge configuration |

TC-005, TC-011 to TC-015 and TC-018 do not depend on the default and stay as they are.

## Coverage

| Requirement | Cases |
| --- | --- |
| FR-RETENTION-005 | TC-001, TC-002, TC-009, TC-010, TC-021 |
| FR-RETENTION-006 | TC-009, TC-022 (and TC-011, TC-012 of #18) |
| FR-RETENTION-010 | TC-020 |

| Use case | Cases |
| --- | --- |
| UC-RETENTION-001 | TC-001, TC-002 |
| UC-RETENTION-002 | TC-009 |
| UC-RETENTION-003 | TC-001, TC-009, TC-010, TC-020, TC-021, TC-022 |
