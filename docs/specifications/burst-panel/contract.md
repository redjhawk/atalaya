# Contract: burst panel (issue #156)

Only the `server` component changes. The `locator` and `agent` components are not affected and do not consume this
contract; it is written for the panel page (served by the same binary) and for the tests. All routes exist on the panel
listener (port 8081) only; the device listener (8080) answers `404`. The `X-Client-Cert-Fingerprint` header is ignored.
All values below are fake.

## GET /anti-theft/{device}/bursts

Path: `device` (string, device id). No query, no body.

### 200 (device exists, also revoked or with no bursts)

Headers: `Content-Type: application/json`, `Cache-Control: no-store`.

| Field | Type | Notes |
|---|---|---|
| `bursts` | array of Burst | ordered by `ts` desc, then `received_at` desc, then `id` desc (binary comparison) |
| `bursts[].id` | string | burst id |
| `bursts[].ts` | integer | capture time, epoch milliseconds |
| `bursts[].received_at` | integer | server reception time, epoch milliseconds |
| `bursts[].fix` | object | location fix |
| `bursts[].fix.lat` | number | degrees |
| `bursts[].fix.lon` | number | degrees |
| `bursts[].fix.acc` | number | accuracy, metres |
| `bursts[].fix.ts` | integer | fix time, epoch milliseconds |
| `bursts[].fix.prov` | string | provider name |
| `bursts[].files` | array of string | received files only, in the fixed order `front_photo`, `back_photo`, `audio`, no repeats |

Only the bursts of `{device}` appear. Example:

```json
{"bursts":[{"id":"burst-0002","ts":1767225600000,"received_at":1767225601000,"fix":{"lat":40.41680,"lon":-3.70380,"acc":12.5,"ts":1767225599000,"prov":"gps"},"files":["front_photo","audio"]}]}
```

Empty: `{"bursts":[]}`.

### Errors

| Status | Cause | Body |
|---|---|---|
| 404 | unknown device (or malformed path) | text, the standard device-not-found message, ends in `\n` |
| 503 | database error | text, the standard database-unavailable message, ends in `\n` |

Idempotent, read-only. A burst or file stored later appears on the next request.

## GET /anti-theft/{device}/bursts/{burst}/{file}

Path: `device` (string), `burst` (string), `file` (one of `front_photo`, `back_photo`, `audio`; exact, case-sensitive).

### 200

Body: the stored bytes unchanged (the first upload). Headers: `Cache-Control: no-store`,
`X-Content-Type-Options: nosniff`, and `Content-Type`:

| file | Content-Type |
|---|---|
| `front_photo` | `image/jpeg` |
| `back_photo` | `image/jpeg` |
| `audio` | `audio/mp4` |

### Errors

| Status | Cause | Body |
|---|---|---|
| 404 | unknown device, burst not registered for the device, burst of another device, `file` not one of the three names, file not yet received | one identical text response for all causes (same status, headers and body), ends in `\n` |
| 503 | database error | text, the standard database-unavailable message, ends in `\n` |

Idempotent, read-only. No partial body.

## GET /anti-theft-captures/{device}

Panel page (HTML) with the same headers and Content-Security-Policy as the other panel pages; the policy gains
`media-src 'self'`. It loads `/static/captures.js` and `/static/captures.css` and fetches the list route once at opening.
The page answers `200` for any `{device}`; the script shows the not-found state when the list answers `404`.
