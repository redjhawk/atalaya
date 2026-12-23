# Technical specification: locator call screening

Functional specification: `functional.md` (this folder). Origin: issue #133 (parent #118), on top of #131 (server routes
`GET /policies/{device}/call` and the `UPDATE_CALL_POLICY` command, already on `main`; no server file changes).
Test cases: `testcases.md` of the change folder `docs/changes/*-issue-133-*`. Decisions: ADR 0003 (the locator's HTTP
client is the mutual TLS one; no token). No new ADR. Single component: `locator` (`apps/locator/`).
**Touches emergencies: human review required.**

## Tiers

| Tier | Change |
| --- | --- |
| Android app (locator) | New package `com.jorge.locator.calls`; `CommandChannel` handles `UPDATE_CALL_POLICY`; `LocatorApplication` and `LocationService` wire it; manifest adds `READ_CONTACTS` and the call-screening service; README. |
| Server | Not affected: the routes and the command type exist (#131). The locator only calls `GET /policies/{device}/call` and acks with the existing ack. |
| Agent | Not affected: granting the role and `READ_CONTACTS` is another issue; the operator does it by hand (FR-CALLSCREEN-024). |
| Database, panel | Not affected. |
| API contract | None in the repo, and no new endpoint. The locator depends on the #131 shapes only: `GET /policies/{device}/call` answers `200 {"mode": "OFF"\|"ALL_CONTACTS"\|"EXPLICIT_LIST", "allowed_numbers": ["+15555550101"], "default_region": "ES"}`; the command is `{"id","type":"UPDATE_CALL_POLICY",...}` with no policy inside; the ack is the existing `{"id","status":"ok"\|"error"}`. `contract.md` (this folder) records these existing shapes completely; nothing new is added to the server. |

## Decision: `CallScreeningService` is enough (no `InCallService`)

The issue asks to verify that Android 14 can cut outgoing calls. `CallScreeningService.onScreenCall` (API 29+) receives
outgoing as well as incoming calls (`Call.Details.callDirection`) and a `CallResponse` with `setDisallowCall(true)`
cuts an outgoing call before it is placed and, with `setRejectCall(true)`, rejects an incoming one silently. So the
`InCallService` alternative is **not** adopted: it needs the default-dialer role, which would replace the phone app.
Platform facts the code relies on and that JVM tests cannot show, to check on the reference device by the manual list
(FR-CALLSCREEN-025):

1. Telecom does not hand emergency calls to a screening app. The decision still checks the emergency number first
   (FR-CALLSCREEN-010) so it never depends on that.
2. Telecom may not hand some calls to numbers in the user's contacts to a screening app. In `EXPLICIT_LIST` an
   outgoing call to a contact that is not in the list is then not cut. The manual list therefore includes that case;
   if the device does not screen it, the result goes back to the owner (outside this change).
3. Without `READ_PHONE_STATE` the locator cannot see an emergency call end. See "Emergency return window".

## Package `com.jorge.locator.calls`

Pure core (no Android class, JVM-tested through fakes) and thin Android adapters (not JVM-tested).

### Policy value and store

`CallPolicy.kt`:

```kotlin
enum class CallMode { OFF, ALL_CONTACTS, EXPLICIT_LIST }
data class CallPolicy(val mode: CallMode, val allowedNumbers: List<String>, val defaultRegion: String) {
    val restricted: Boolean  // mode != OFF
    companion object { val DEFAULT = CallPolicy(CallMode.OFF, emptyList(), "ES") }
}
fun parseCallPolicy(text: String): CallPolicy?   // null when it is not the FR-CALLPOLICY shape
fun encodeCallPolicy(policy: CallPolicy): String
```

`parseCallPolicy` validates by hand from a `JsonElement` (a `@Serializable` data class would accept wrong shapes through
defaults): an object with `mode` (one of the three strings), `allowed_numbers` (array of at most 1000 strings, each a
valid E.164: `+`, 2 to 15 digits, the first not `0`) and `default_region` (exactly two ASCII uppercase letters). Extra
fields are ignored. Anything else (invalid JSON, empty body, wrong type, missing field) is `null` (FR-CALLSCREEN-016,
TC-034).

`CallPolicyStore(dir: File)`: file `call-policy.json`, written with `writeAtomically` (`queue/Files.kt`).
`load(): CallPolicy` returns `DEFAULT` when the file is missing, unreadable or does not parse (FR-CALLSCREEN-016,
TC-016, TC-035); `save(policy)` swallows `IOException` (the screener keeps the value in memory). It is the only place
that writes data of calls (FR-CALLSCREEN-018) and holds the allowed numbers only.

### Number normalization

`PhoneNumbers.kt`: `fun normalizeE164(raw: String?, region: String): String?`; `fun isE164(text: String): Boolean`.

No phone-number library is a dependency of the locator and an agent cannot add one (`libs.versions.toml` belongs to a
human), so the normalizer is small and explicit:

1. `null` or blank → `null`. Remove a leading `tel:` (any case).
2. Keep ASCII digits; skip the separators space, `-`, `.`, `(`, `)`, `/`; a `+` only as the first character. Any other
   character (letters, `*`, `#`, a second `+`) → `null` (TC-003).
3. Starts with `+` → candidate `+digits`. Else starts with `00` → `+` and the digits after `00`. Else national: look
   the region up in the table below (unknown region → `null`); drop the trunk prefix when present and the rest then has
   the national length; require the national length; candidate `+<calling code><national>`.
4. The candidate must pass `isE164`; otherwise `null`.

| Region | Calling code | National length | Trunk prefix |
| --- | --- | --- | --- |
| `ES` | 34 | 9 | none |
| `FR` | 33 | 9 | `0` |
| `PT` | 351 | 9 | none |
| `GB` | 44 | 10 | `0` |
| `US`, `CA` | 1 | 10 | `1` |

Examples: `600 00 00 01` + `ES` → `+34600000001`; the same digits + `FR` → `+33600000001`; `0034600000001` → `+34600000001`;
`(555) 555-0101` + `US` → `+15555550101`; `555-0102` + `US` → `null`; `12`, `abc`, `*#06#` → `null`. A region outside
the table normalizes only numbers with `+` or `00` (known limitation; a row added to the table extends it; a library
would replace the table: manual follow-up below).

### The decision

`CallScreener.kt`, ports and class:

```kotlin
enum class CallDirection { OUTGOING, INCOMING }
enum class CallVerdict { ALLOW, BLOCK }
interface ContactBook { val readable: Boolean; fun numbers(): List<String> }  // numbers() may throw
fun interface EmergencyNumbers { fun isEmergency(number: String): Boolean }
fun interface CallRole { fun held(): Boolean }

class CallScreener(store: CallPolicyStore, contacts: ContactBook, emergency: EmergencyNumbers, role: CallRole, clock: Clock) {
    fun policy(): CallPolicy
    fun replacePolicy(policy: CallPolicy)              // saves, then makes it the one in force
    fun decide(direction: CallDirection, number: String?): CallVerdict   // number null = hidden; never throws
    fun emergencyCallStarted()
    fun emergencyCallEnded()
    val roleHeld: Boolean
}
```

- State: `@Volatile var current: CallPolicy?`, loaded lazily from the store on the first use (so decisions work from the
  first call without the service or the network, FR-CALLSCREEN-013). `replacePolicy` is `@Synchronized`: it saves, then
  assigns. A decision reads `current` once into a local, so a call decided after the assignment follows the new
  policy and one decided before it the old one; nothing is ever cut afterwards because the screener has no handle on
  calls in progress (FR-CALLSCREEN-017). Contacts are read per call and never cached (FR-CALLSCREEN-006, 018).
- Order of `decide`, all inside one `try`:
  1. `!role.held()` → `ALLOW` (FR-CALLSCREEN-021).
  2. `OUTGOING` with a non-null number and `emergency.isEmergency(number)` → `ALLOW`, before the policy and before any
     normalization (FR-CALLSCREEN-010, TC-015..017). It calls `emergencyCallEnded()` (see below).
  3. Policy `OFF` → `ALLOW` (hidden callers too, TC-001).
  4. `INCOMING` and the emergency return window is open → `ALLOW`, also hidden (FR-CALLSCREEN-011).
  5. `number == null` → `BLOCK` (FR-CALLSCREEN-004).
  6. `normalizeE164(number, policy.defaultRegion)` null → `BLOCK`.
  7. `EXPLICIT_LIST`: `ALLOW` iff the normalized number is in `allowedNumbers`; the contacts are not read (TC-010).
     `ALL_CONTACTS`: if `!contacts.readable` → `BLOCK` without reading (TC-041); else `ALLOW` iff some agenda number,
     normalized with the same region, equals it; a number that does not normalize is skipped (TC-008).
  - Any `Exception` inside (agenda read, normalizer): `OUTGOING` emergency → `ALLOW`, otherwise `BLOCK` when the policy
    in force is restricted and `ALLOW` when it is `OFF`/unknown (the restriction is applied, not skipped, FR-CALLSCREEN-012,
    TC-022). Nothing is logged; the exception is swallowed.
- Concurrency: the policy is an immutable snapshot, the contacts list is a local per call, the window is two
  `@Volatile` longs; decisions need no lock (TC-053).

### Emergency return window

`emergencyCallStarted()` sets "active"; `emergencyCallEnded()` clears it and stores `endedAtMs = clock.nowMs()`. An
incoming call is let through when "active" or `now - endedAtMs < 5 min` (strict: `4:59` allowed, `5:01` blocked,
TC-018, TC-020: each end moves the window). Only an emergency call opens it (TC-019). It lives in memory in the
`CallScreener`, which is process-wide (held by `LocatorApplication`), so recreating the location service keeps it and a
dead process loses it; nothing about it is written anywhere (TC-021, FR-CALLSCREEN-018).

**Limitation (human review).** Telecom hands no emergency call to a screening app and `READ_PHONE_STATE` is forbidden
(FR-CALLSCREEN-024), so the locator cannot observe the real start and end of an emergency call. The service therefore
reports `emergencyCallEnded()` when `decide` sees an outgoing emergency number (the only emergency signal there is, in
case a device does hand them over), which counts the 5 minutes from the dial, not from the hang-up. Android's own
emergency-callback handling is the first line for the callback; the locator window is the second. The manual list
(FR-CALLSCREEN-025) checks the callback on the reference device; if it is blocked there, the owner decides (outside this
change). The core keeps `Started`/`Ended` so a better signal would only need an adapter.

### Fetching the policy

`CallPolicyHttp(http: OkHttpClient)`: `fun fetch(api: HttpUrl, deviceId: String): CallPolicy?` — blocking
`GET {api}/policies/{device id}/call` (same shape as `LockSchedulesHttp`); `200` with a body `parseCallPolicy` accepts →
the policy; any other status, `IOException` or invalid body → `null` (FR-CALLSCREEN-016). No body, no query, no header
beyond what the mutual TLS client sends (FR-CALLSCREEN-019).

`CallPolicies(screener: CallScreener, fetch: suspend () -> CallPolicy?)` (in `CallPolicies.kt`):

- `suspend fun onServiceStarted()`: `fetch()`; non-null → `screener.replacePolicy`. Never throws (TC-045: a failing
  fetch does not stop the service). The location service launches it in `onCreate` on `Dispatchers.IO`, like
  `kiosk.onServiceStarted()`.
- `suspend fun updatePolicy(): Boolean` (the `UPDATE_CALL_POLICY` handler): `fetch()`; `null` → `false` (nothing
  changes); else `replacePolicy` and return `!(policy.restricted && !screener.roleHeld)` (FR-CALLSCREEN-014: the policy
  stays saved even when the ack is `error`).
- Both go through one `Mutex`, so a start-up fetch and a command fetch never apply out of order.
- `LocatorApplication` builds `fetch` as the kiosk does: on `Dispatchers.IO`, `null` without a request when
  `enrolment.sendingApi()` or `deviceId()` is `null` (FR-CALLSCREEN-013, TC-025).

### Command

`commands/CommandChannel.kt`: new `interface CallPolicyCommandHandler { suspend fun updatePolicy(): Boolean }` (`CallPolicies`
implements it), a `@Volatile var calls: CallPolicyCommandHandler?` next to `kiosk`, the constant
`UPDATE_CALL_POLICY = "UPDATE_CALL_POLICY"` and one branch in `carryOut`: `UPDATE_CALL_POLICY -> calls?.updatePolicy() ?: false`.
Everything else is reused unchanged: the pending path on connect, the ack over the socket or HTTP, and `DoneCommands`
(persisted ids with their status), which gives FR-CALLSCREEN-014/015: a repeated `id` is not applied again and is
re-acked with the stored status, `ok` or `error` (TC-031, TC-032). `LocationService` sets `calls` in `onCreate` and
clears it in `onDestroy`, like `kiosk`.

### Android adapters (thin, not JVM-tested)

- `LocatorCallScreeningService : CallScreeningService` (`calls/`): `onScreenCall(details)` maps the call to
  `(direction, number)`: direction from `details.callDirection` (`DIRECTION_OUTGOING`, `DIRECTION_INCOMING`; anything else
  → allow); a handle whose scheme is not `tel` (SIP, VoIP) → allow (not a cellular call, out of scope); the number is the
  `tel:` scheme-specific part; it is `null` (hidden) when the handle is `null` or, for an incoming call,
  `details.handlePresentation != TelecomManager.PRESENTATION_ALLOWED`. Then `respondToCall(details, response)` where
  `BLOCK` is `CallResponse.Builder().setDisallowCall(true).setRejectCall(true).setSkipNotification(true).build()`
  (no ring, no vibration, no call screen; Android's own history is not ours to control, so the call-history flag is
  not set: its name would also trip the TC-052 source scan) and `ALLOW` is the default
  `CallResponse.Builder().build()`. The screener comes from `(application as LocatorApplication).callScreener`. No log
  call, no storage, no other Android API.
- `AndroidContactBook(context)`: `readable` is `checkSelfPermission(READ_CONTACTS) == GRANTED`, read each time;
  `numbers()` queries `ContactsContract.CommonDataKinds.Phone.CONTENT_URI` with the projection `NUMBER` **only** (no
  name, no other column, FR-CALLSCREEN-018..020) and returns the strings.
- `AndroidEmergencyNumbers`: `PhoneNumberUtils.isEmergencyNumber(number)` (the SIM and country now, no permission,
  `@Suppress("DEPRECATION")`); a `SecurityException` falls back to `112` and `911` only.
- `AndroidCallRole(context)`: `RoleManager.isRoleHeld(RoleManager.ROLE_CALL_SCREENING)`, read per call, so granting or
  revoking it needs no restart (FR-CALLSCREEN-022).

### Manifest

`apps/locator/app/src/main/AndroidManifest.xml`:

- `<uses-permission android:name="android.permission.READ_CONTACTS" />` and no other permission (FR-CALLSCREEN-024).
- `<service android:name=".calls.LocatorCallScreeningService" android:exported="true" android:permission="android.permission.BIND_SCREENING_SERVICE">`
  with `<intent-filter><action android:name="android.telecom.CallScreeningService" /></intent-filter>`. The service
  permission is on the component, not a `uses-permission`. No receiver, no provider.

### Wiring

- `LocatorApplication`: `callScreener = CallScreener(CallPolicyStore(filesDir), AndroidContactBook(this), AndroidEmergencyNumbers(), AndroidCallRole(this), WallClock)` and
  `callPolicies = CallPolicies(callScreener) { ... }` (fetch built with `CallPolicyHttp(http)` as above).
- `LocationService.onCreate`: `commands.calls = app.callPolicies`; `scope.launch(Dispatchers.IO) { app.callPolicies.onServiceStarted() }`.
  `onDestroy`: `calls = null`.
- Nothing else changes: tracking, one-shot, queue, command connection and kiosk code are not touched (FR-CALLSCREEN-023).
  Kiosk visible plus an allowed incoming call is the existing FR-KIOSK-027 behaviour; the screener adds no screen.

## Errors, compatibility, migration

- Every failure keeps the saved policy (FR-CALLSCREEN-013, 016). No new user-visible message.
- Compatibility: an older server never sends `UPDATE_CALL_POLICY`; an older locator acks an unknown type `error`
  (existing behaviour). A device without the role or without `READ_CONTACTS` runs as before (FR-CALLSCREEN-021).
- No schema, no migration, no data deletion. The new file `call-policy.json` is additive; removing it returns the
  default `OFF`. Rollback: the previous APK ignores it.

## Documentation

`apps/locator/README.md`: new section "Call policy" (FR-CALLSCREEN-025) with literal markers the docs test reads: the
three mode names, normalization with the default region (the `ES`/`FR` example `600 00 00 01`), hidden numbers,
emergency numbers and the 5-minute return window (with the limitation above), the saved policy and when it is requested
(`service start`, `UPDATE_CALL_POLICY`), the statement that no call log is kept or sent, the root commands
`pm grant com.jorge.locator android.permission.READ_CONTACTS` and
`cmd role add-role-holder android.app.role.CALL_SCREENING com.jorge.locator 0`, and the new items of the manual list of
the reference device (Android 14), including an outgoing call to a contact that is not in `EXPLICIT_LIST`. Example
numbers are fake (`+34600000001`).

## Files to change

| File | Change |
| --- | --- |
| `apps/locator/app/src/main/java/com/jorge/locator/calls/CallPolicy.kt` | new: value, parse, encode |
| `.../calls/CallPolicyStore.kt` | new: `call-policy.json` |
| `.../calls/PhoneNumbers.kt` | new: normalizer, `isE164` |
| `.../calls/CallScreener.kt` | new: ports, decision, window |
| `.../calls/CallPolicyHttp.kt` | new: `GET` of the policy |
| `.../calls/CallPolicies.kt` | new: start-up fetch, `UPDATE_CALL_POLICY` handler |
| `.../calls/LocatorCallScreeningService.kt` | new: Android service |
| `.../calls/AndroidContactBook.kt`, `AndroidEmergencyNumbers.kt`, `AndroidCallRole.kt` | new: adapters |
| `.../commands/CommandChannel.kt` | handler, constant, branch in `carryOut` |
| `.../LocatorApplication.kt`, `.../LocationService.kt` | wiring |
| `apps/locator/app/src/main/AndroidManifest.xml` | `READ_CONTACTS`, the service |
| `apps/locator/README.md` | section and manual list |

### Manual follow-ups (outside the code stages)

- The agent granting and re-granting the role and `READ_CONTACTS` after updates (another issue; the operator grants by hand).
- Replacing the region table with a phone-number library needs a `libs.versions.toml` entry added by a human.
- The emergency return window (limitation above) and the contacts-screening behaviour (fact 2) need the owner's check
  on the reference device.

## Tests (test case → file)

All under `apps/locator/app/src/test/java/com/jorge/locator/`. Harness `calls/CallsHarness.kt` holds the fakes (contact
book with a read counter and a failing mode, emergency detector for `112` and `911`, role, clock, a temp `filesDir`) and
builds `CallScreener`, `CallPolicies` and, for the command cases, a `CommandChannel` with `MockWebServer` as
`CommandChannelTest` does.

| Test file | TCs |
| --- | --- |
| `calls/DecisionModesTest.kt` | TC-001, 002, 003, 004, 005, 006, 010, 053 |
| `calls/ContactsDecisionTest.kt` | TC-007, 008, 009, 041, 042, 043 |
| `calls/RegionTest.kt` | TC-011, 012, 013 |
| `calls/EmergencyTest.kt` | TC-015, 016, 017, 018, 019, 020, 021, 022 |
| `calls/PolicySyncTest.kt` | TC-014, 023, 024, 025, 026, 033, 034, 035 |
| `calls/PolicyCommandTest.kt` | TC-027, 028, 029, 030, 031, 032, 036 |
| `calls/CallsPrivacyTest.kt` | TC-037, 038, 039, 052 |
| `calls/RoleTest.kt` | TC-040, 044 |
| `calls/CallsCoexistenceTest.kt` | TC-045, 046 (uses `foreground/ServiceHarness.kt`, `kiosk/KioskHarness.kt`) |
| `ManifestTest.kt` (edited) | TC-047, 048: `ALLOWED_PERMISSIONS` gains `READ_CONTACTS`; `FORBIDDEN_PERMISSIONS` gains `ANSWER_PHONE_CALLS`, `PROCESS_OUTGOING_CALLS`, `WRITE_CONTACTS`; the existing cases that used `READ_CONTACTS` as the extra look-alike use `WRITE_CONTACTS` |
| `calls/CallScreeningManifestTest.kt` | TC-049 |
| `calls/CallsDocsTest.kt` | TC-050, 051 |

TC-052 scans `apps/locator/app/src/main/java/com/jorge/locator/calls/` with this literal list of allowed sinks: `okhttp3`
only in `CallPolicyHttp.kt`; `writeAtomically` only in `CallPolicyStore.kt`; `ContentResolver` only in
`AndroidContactBook.kt`; `PhoneNumberUtils` only in `AndroidEmergencyNumbers.kt`; `RoleManager` only in
`AndroidCallRole.kt`; no `android.util.Log`, `Timber`, `println`, `CallLog`, `TelephonyManager`, `PhoneStateListener`,
`TelephonyCallback`, `SharedPreferences`, `openFileOutput`, `SQLite`. The service answers on the platform API only.

## Requirement map

| TS | Covers | Statement |
| --- | --- | --- |
| TS-CALLSCREEN-001 | FR-CALLSCREEN-001..004, 007 | `CallScreener.decide`: ordered rules over mode, direction, hidden and the allowed list. |
| TS-CALLSCREEN-002 | FR-CALLSCREEN-005, 006, 008 | Per-call agenda read; both sides normalized with the policy region by `normalizeE164`. |
| TS-CALLSCREEN-003 | FR-CALLSCREEN-009, 013 | Lazy load from the store; no network in `decide`; start-up fetch only after the service starts. |
| TS-CALLSCREEN-004 | FR-CALLSCREEN-010..012 | Emergency check first, in memory return window, exceptions resolved without throwing. |
| TS-CALLSCREEN-005 | FR-CALLSCREEN-013..017 | `CallPolicyHttp`, `CallPolicies`, `CallPolicyStore`, the `CommandChannel` branch with `DoneCommands`. |
| TS-CALLSCREEN-006 | FR-CALLSCREEN-018..020 | `calls/` writes only `call-policy.json`, sends only the policy `GET`, logs nothing; source scan. |
| TS-CALLSCREEN-007 | FR-CALLSCREEN-021, 022 | Role and permission read per call in the adapters. |
| TS-CALLSCREEN-008 | FR-CALLSCREEN-023 | No existing component touched beyond the wiring and one command branch. |
| TS-CALLSCREEN-009 | FR-CALLSCREEN-024 | Manifest: `READ_CONTACTS` and the screening service only. |
| TS-CALLSCREEN-010 | FR-CALLSCREEN-025 | README section and manual list. |

## Refactoring

None. `CommandChannel` gets one handler and one branch, as the kiosk did; no existing code moves.
