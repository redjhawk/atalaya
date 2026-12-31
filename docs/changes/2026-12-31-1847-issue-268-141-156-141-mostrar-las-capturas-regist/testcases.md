# Test cases — #268 (part of #156), component `locator`

## Scope

The specifications of #156 assign no behaviour to `locator`:

- `docs/specifications/burst-panel/contract.md` (line 3): "Only the `server` component changes. The `locator` and `agent`
  components are not affected and do not consume this contract."
- `docs/specifications/burst-panel/technical.md`: `locator` is "Not affected".
- Every `FR-BURSTPANEL-*` and `UC-BURSTPANEL-*` requirement is a server behaviour. Their cases (TC-001…TC-038 of
  `docs/changes/2026-12-31-0900-issue-156-141-mostrar-las-capturas-registradas-en/testcases.md`) stay there.

The only thing provable on this side is that `locator` stays outside the contract: it neither calls nor serves the panel
routes. That is covered by the contract case below. All hosts and ids are fake.

## Contract tests

| TC | Covers | Level | Given / When / Then | Corner cases |
|---|---|---|---|---|
| TC-LOC-001 (contract) | contract `GET /anti-theft/{device}/bursts`, `GET /anti-theft/{device}/bursts/{burst}/{file}`, `GET /anti-theft-captures/{device}` (panel listener only; the device listener answers 404) | integration, JVM, OkHttp MockWebServer standing in for the device listener | **Given** the locator configured against a MockWebServer that answers `404` to any path it does not know, with a device id `device-0001` and a stored burst `burst-0002` (fake) **When** the locator runs a full capture cycle (location report, burst upload with `front_photo`, `back_photo` and `audio`, resend of pending files) **Then** the recorded requests contain no path starting with `/anti-theft/` or `/anti-theft-captures/` (literal count 0), and no request uses `GET` for a bursts list or a burst file | Burst with only some files; empty burst; resend after a failed upload; server answering 404 or 503 to the device routes does not make the locator call a panel route |
| TC-LOC-002 (contract) | contract example list body `{"bursts":[{"id":"burst-0002",...}]}` and `{"bursts":[]}` | integration, JVM, MockWebServer | **Given** a MockWebServer that answers every request with the contract's example JSON body (`{"bursts":[{"id":"burst-0002","ts":1767225600000,"received_at":1767225601000,"fix":{"lat":40.41680,"lon":-3.70380,"acc":12.5,"ts":1767225599000,"prov":"gps"},"files":["front_photo","audio"]}]}`) and `{"bursts":[]}` on alternate runs **When** the locator performs its normal device-API calls **Then** its observable state (pending bursts, sent files, reported status) is identical to the run with a plain `200` empty body: the locator does not parse or act on the panel list shape | Both example bodies; the empty list; `Cache-Control: no-store` header present or absent |

## Requirements

No `FR-BURSTPANEL-*` or `UC-BURSTPANEL-*` ID is implemented in `locator`; none is listed to cover for this component.
No other `locator` code or behaviour change is expected: `apps/locator/` stays as it is apart from these tests.
