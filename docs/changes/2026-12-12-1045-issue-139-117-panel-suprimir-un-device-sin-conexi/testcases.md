# Test cases: delete a device from the panel (#117), component `locator`

Specification: `docs/specifications/device-deletion/functional.md`; contract: `docs/specifications/device-deletion/contract.md`.
Parent catalogue: `docs/changes/2026-12-12-1034-issue-117-panel-suprimir-un-device-sin-conexion-de/testcases.md`.

## Scope of this component

The contract states that no Android app change is needed, and the technical specification lists the app as not
affected. The locator neither calls `POST /devices/{device}/delete` nor reads `GET /devices`: both live on the panel
listener (8081), which the app never talks to. The only locator-visible effect of the change is
**FR-DELETE-017**: after the deletion, the device API rejects the device's requests exactly as it rejects an unenrolled
device (`401`, or `404` for an unknown route). So this component's cases prove that the locator, unchanged, stays
well-behaved against those rejections, and that it holds no dependency on the new route. If a case below fails, that
is a defect in the locator or a gap in the contract: report it as blocked with `Category: contract`; do not work
around it.

Requirements to cover for this component: FR-DELETE-017 (device side), FR-DELETE-011 (the device never uses the
route), FR-ENROL-016 (the app creates/changes no device or fingerprint on the server). No `UC-DELETE-*` flow
is driven from the app; UC-DELETE-004 (reject the deleted device) and UC-DELETE-005 (enrol again) are covered by the
`server` component and, on the app side, by TC-201 and TC-204.

## Conventions

- JVM unit tests with OkHttp `MockWebServer` as the device API, fake clock and queue, as in
  `queue/ConfirmationTest.kt` and `commands/CommandChannelTest.kt`. No device or emulator.
- Fake values: device `dev-a`, coordinates near `0, 0`. No real fingerprints or hostnames.
- Where a case is already proved by an existing test, the case says so: the tests stage reuses it and adds a test only
  for what is missing.

## Summary

| TC | Level | Covers |
| --- | --- | --- |
| TC-201 | integration | FR-DELETE-017, UC-DELETE-004 |
| TC-202 | integration | FR-DELETE-017, UC-DELETE-004 |
| TC-203 | integration | FR-DELETE-017, UC-DELETE-004 |
| TC-204 | integration | FR-DELETE-017, UC-DELETE-005 |
| TC-205 | integration (contract) | FR-DELETE-011, FR-ENROL-016 |
| TC-206 | integration (contract) | FR-DELETE-017 |

## Cases

### TC-201 — Telemetry rejected as unenrolled keeps the data and does not crash
- Covers: FR-DELETE-017, UC-DELETE-004. Level: integration. Existing proof: `ConfirmationTest` TC-081 (401 and 404).
- Given a queue holding 2 fixes and 1 sample, and the device API answering `401 Unauthorized` (then, in a second run,
  `404`) to `POST /telemetry/dev-a` as it does for an unenrolled device. When the sender runs a batch.
  Then the result is a failure, no confirmed batch is reported, and the queue still holds exactly the same 2 fixes and
  1 sample with the same ids and values.
- Corners: a retry resends the same ids and values; repeated rejections keep the queue unchanged and the sender stays
  usable (no exception, no loop without backoff).

### TC-202 — Rejected request later accepted (device enrolled again)
- Covers: FR-DELETE-017, UC-DELETE-004. Level: integration.
- Given the device API answering `401` to a batch and then `200` with a valid confirmation to the next one. When the
  sender retries. Then the retained elements are sent again and, on the `200`, removed from the queue; nothing is
  lost or duplicated.

### TC-203 — Command channel refused as unenrolled
- Covers: FR-DELETE-017, UC-DELETE-004. Level: integration. Existing proof: `CommandChannelTest` (a `401` on the
  connection, line ~256).
- Given the device API refusing the command connection with `401` (the response of an unenrolled device), and
  `GET /commands/dev-a` and `POST /commands/dev-a/ack` answering `401`. When the channel connects and fetches commands.
  Then no command is executed or acknowledged, the channel does not crash, and it retries on its existing schedule
  without a tight loop.
- Corner: after a later `101`/`200` (enrolled again) the channel works normally.

### TC-204 — No local state ties the app to the deleted server record
- Covers: FR-DELETE-017, UC-DELETE-005. Level: integration.
- Given the same app configuration (device id `dev-a`, same certificate) after the server answered `401` for a while.
  When the server answers `200` again to the same request, with no change in the app. Then the app resumes sending
  with the same id and the same client certificate, with no re-registration step or extra request.

### TC-205 — Contract: the app never uses the panel route or creates devices
- Covers: FR-DELETE-011, FR-ENROL-016. Level: integration (contract).
- Given a `MockWebServer` recording every request, and the app running a complete cycle (locations, telemetry batch,
  command fetch, ack, refresh). When the cycle ends. Then no recorded request has the path `/devices` or
  `/devices/{id}/delete`, or uses a method/path that creates or changes a device or fingerprint; the only paths are
  `/telemetry/dev-a`, `/commands/dev-a`, `/commands/dev-a/ack`, plus the existing command connection.

### TC-206 — Contract: the example server answers do not break the telemetry client
- Covers: FR-DELETE-017. Level: integration (contract). Derived from the contract examples (`404 device not found\n`,
  `409 device not deletable\n`, `503 database unavailable\n` with `Content-Type: text/plain`).
- Given the device API answering `POST /telemetry/dev-a` with each of those statuses and bodies. When a batch is
  sent. Then every one is a failure with the queue unchanged (the bodies are not parsed as a confirmation). The
  `204` with empty body is also a failure, not a confirmed batch.
