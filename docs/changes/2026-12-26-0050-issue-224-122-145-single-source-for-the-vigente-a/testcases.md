# Test cases: una sola regla de vigente (issue #224)

Internal refactoring with no new behaviour. The cases prove, through the public routes, that the panel and the device
API apply the same definition of vigente (FR-ANTITHEFT-032), which `anti-theft-mode` already defines. No use cases
exist for this change (`no-use-cases.md`). All run at integration level: real routers on both listeners, a temporary
SQLite database and a manual server clock. Ids, fingerprints and times are obvious fake values.

Let `T0` be the activation instant and `END = T0 + 1 h`. "Panel" is `GET /anti-theft/{device}` on port 8081; "device" is
`GET /anti-theft-status/{device}` on port 8080 with the device's own fingerprint.

| TC | Covers | Level | Given / When / Then | Corner cases |
|---|---|---|---|---|
| TC-001 | FR-ANTITHEFT-032, FR-ANTITHEFT-017 | integration | Given a device with no activation. When the panel and the device are read. Then the panel returns `{"activation": null}` and the device returns `{"active": false, "ends_at": null}`. | Empty state; device never activated. |
| TC-002 | FR-ANTITHEFT-032, FR-ANTITHEFT-017 | integration | Given an activation made at `T0`. When the clock is at `END - 1 ms` and both are read. Then the panel returns the activation with `ends_at` = `T0 + 3600000 ms` and the device returns `active` `true` with that same literal `ends_at`. | Last instant before the end. |
| TC-003 | FR-ANTITHEFT-032 | integration | Given the same activation. When the clock is exactly `END` and no expiry job has run, and both are read. Then the panel returns `{"activation": null}` and the device returns `active` `false`, `ends_at` `null`. | Exact end instant, row still open in the database. |
| TC-004 | FR-ANTITHEFT-032 | integration | Given the same activation. When the clock is `END + 1 ms` before the job runs, and both are read. Then panel `null`, device `active` `false`, `ends_at` `null`. | After the end, before the expiry job. |
| TC-005 | FR-ANTITHEFT-032, FR-ANTITHEFT-018 | integration | Given the same activation, expired by the job at `END`. When both are read. Then the result is the same as TC-004 (panel `null`, device inactive). | Row closed `EXPIRED`; open and closed rows give the same answer. |
| TC-006 | FR-ANTITHEFT-032 | integration | Given an activation vigente at `END - 1 ms`. When renew and deactivate are sent at that instant. Then each answers `200` and the device sees `active` `true`. | Last instant where mutation is accepted. |
| TC-007 | FR-ANTITHEFT-032 | integration | Given the same activation. When renew is sent at exactly `END`, and separately deactivate at exactly `END`. Then each answers `409`, nothing changes (no new event, same `ends_at` in history), and the device sees `active` `false`. | Exact end; `409` exactly where the device sees `false`; no reopening. |
| TC-008 | FR-ANTITHEFT-032 | integration | Given the same activation. When renew and deactivate are sent at `END + 1 ms` before the job. Then both answer `409` and the device sees `active` `false`. | After the end, before the job. |
| TC-009 | FR-ANTITHEFT-032, FR-ANTITHEFT-017, FR-ANTITHEFT-018 | integration | Given an activation renewed at `T0 + 10 min`. When the clock is at the old end `T0 + 1 h` and both are read. Then the panel shows the activation with `ends_at` = `T0 + 70 min` and the device shows `active` `true` with the same `ends_at`. | Renewal moves the end; the old end no longer matters. |
| TC-010 | FR-ANTITHEFT-032 | integration | Given a deactivated activation whose original end has not been reached. When both are read. Then the panel returns `null`, the device returns `active` `false`, and renew and deactivate answer `409`. | Closed row with a future `ends_at` is not vigente for either. |
| TC-011 | FR-ANTITHEFT-032, FR-ANTITHEFT-022 | integration | Given device A with a vigente activation and device B with an expired one. When both devices are read on both listeners. Then A is `active` `true` on both with its own `ends_at`; B is `null` and `active` `false`. | Isolation between devices; the rule is per device. |
| TC-012 | FR-ANTITHEFT-032, FR-ANTITHEFT-017 | integration (feature path) | Follows `feature-path.md`: deactivate, read both, activate, read both, renew, read both, deactivate, read both, renew. Then the values are: `null`/`false`+`null`; the activation/`true` with the same `ends_at`; a later `ends_at` on both; `null`/`false`+`null`; and `409`. | Full flow; every step compares panel and device. |
| TC-013 | FR-ANTITHEFT-032 | integration | Given an activation crossing its end during a server restart (new router on the same database). When the clock is at `END` and both are read. Then panel `null` and device `active` `false`, with or without the expiry having run. | Restart across the end. |

## Coverage

- FR-ANTITHEFT-032: TC-001 to TC-013.
- Existing tests for FR-ANTITHEFT-017 and FR-ANTITHEFT-018 (`server/tests/anti_theft.rs`, `anti_theft_expiry.rs`) stay as they are and keep passing: they prove the refactoring changes no behaviour.
