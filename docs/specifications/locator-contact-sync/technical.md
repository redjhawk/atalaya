# Technical specification: locator contact sync

Functional specification: `functional.md` (this folder). Origin: issue #132 (parent #118), on top of #131 (server routes,
merged; see `../contact-sync/technical.md`, which stays as it is). Test cases:
`docs/changes/2026-12-23-1556-issue-132-118-sincronizar-la-agenda-del-locator-c/testcases.md` (TC-001 to TC-048).
Decisions: ADR 0003 (identity by client certificate; the existing mutual-TLS client is reused). No new ADR.
Single component to change: `locator`. The server, its routes and the agent are not touched.

Sensitive change (reads personal data, new `READ_CONTACTS` permission): human review and merge (AGENTS.md rule 6).

## Prerequisites

- #131 is merged: `POST /contacts/{device}/sync` and `GET /policies/{device}/call` exist. The locator depends only on the
  shapes in "Wire shapes" below.
- libphonenumber. The trusted comment on the issue says `com.googlecode.libphonenumber:libphonenumber` 9.0.46 is on `main`
  (PR #210) as `libs.libphonenumber` in the catalogue and `implementation(libs.libphonenumber)` in
  `apps/locator/app/build.gradle.kts`. The working tree this stage read predates it (neither file mentions it). The code
  stages must run on a tree that has it. If `libs.libphonenumber` is missing when they start, the change is blocked on
  that, because `libs.versions.toml` and `build.gradle.kts` belong to a human and are outside the editable paths. No other
  dependency is needed: `java.time`, `kotlinx.serialization`, OkHttp, coroutines and MockWebServer already exist.

## Tiers

| Tier | Change |
| --- | --- |
| Locator domain (new `contacts` package, plain Kotlin) | `PhoneNumbers` (E.164 with libphonenumber), `buildPhoto` (names, dedupe, order, cap), `ContactSync` (triggers, debounce, backoff, one run at a time), `SyncStore`, `ContactsHttp`. JVM-tested with fakes. |
| Locator Android adapters | `AndroidContactSource` (`ContentResolver`, name and number columns only), `ContactObserver` (`ContentObserver`), wiring in `LocatorApplication` and `LocationService`. Not JVM-tested; manual checklist. |
| Locator network | `GET {api}/policies/{device id}/call` and `POST {api}/contacts/{device id}/sync` over the existing mutual-TLS client. |
| Locator persistence | One private file in `filesDir`: `contact-sync.json` (region and next-due time only). No migration. |
| Locator manifest | Adds `READ_CONTACTS`. |
| Server, agent, panel | Not affected: routes and payloads exist (#131). |
| API contract | None in the repo; single component, so no `contract.md`. The shapes used are fixed below. |
| CI | Not affected. |

## Wire shapes (from #131, unchanged)

- Request: `POST {api}/contacts/device-test-001/sync`, `Content-Type: application/json`, body
  `{"contacts":[{"name":"Ana Ejemplo","number":"+34600000001"}]}`. Only the keys `contacts`, `name`, `number`. Whole agenda
  every time (a snapshot). Server limits: at most 5000 entries; `name` 1 to 100 characters, not only whitespace; `number`
  E.164 (`+`, 2 to 15 digits, first not `0`).
- Response: `200 {"contacts": 1}` is the only success. Anything else (`401`, `400`, `404`, `503`, other) is a failure.
- Policy: `GET {api}/policies/device-test-001/call` → `200 {"mode":"ALL_CONTACTS","allowed_numbers":["+15555550101"],
  "default_region":"ES"}`. The locator reads only `default_region`, and accepts it only when it is two ASCII uppercase
  letters; anything else (non-200, not JSON, missing or invalid region) is "not obtained".
- Both calls carry no identity header and no token: the edge forwards the client certificate (ADR 0003).

## Components

All under `apps/locator/app/src/main/java/com/jorge/locator/contacts/`.

### `PhoneNumbers.kt` (pure)

```kotlin
fun normalizeE164(raw: String, region: String): String?   // null = cannot be normalised
```

- `PhoneNumberUtil.getInstance()`; `parse(raw, region)`; a `NumberParseException` → `null`; `!isPossibleNumber(parsed)` →
  `null` (the possible-length rule, not `isValidNumber`: `+15555550101` is sent, FR-LOCCONTACTS-008); else
  `format(parsed, E164)`. The result must also match `^\+[1-9][0-9]{1,14}$`, else `null` (FR-LOCCONTACTS-007).
- `00` prefixes follow the region's international dialling prefix (`0034 600 000 002` with `ES`). Service codes (`*123#`),
  letters and too-short digits give `null`. An unknown region code falls back to `ES` (a policy region the library does not
  know must not drop the agenda). No exception leaves the function and no value is logged.

### `ContactPhoto.kt` (pure)

```kotlin
data class RawContact(val name: String?, val numbers: List<String>)
data class Entry(val name: String, val number: String)
fun buildPhoto(contacts: List<RawContact>, region: String): List<Entry>
fun encodePhoto(entries: List<Entry>): String       // {"contacts":[{"name":..,"number":..}]}
const val MAX_ENTRIES = 5000
const val MAX_NAME = 100
```

Per contact, per number: normalise (`null` → skip, FR-003/008); `name = raw.name?.trim()`; empty or `null` → the entry's own
E.164 number (FR-004); longer than 100 characters → the first 100 code points (not splitting a surrogate pair, so the
server's `chars().count()` stays ≤ 100). Then `distinct()` on `Entry` (FR-005), sort by `name` then `number` (`String`
natural order, FR-006), `take(5000)`. `encodePhoto` builds the JSON with `kotlinx.serialization` from a `@Serializable`
payload class with exactly these two levels, so no other key can appear (FR-001); an empty list is `{"contacts":[]}`
(FR-019). Reading never touches any other column, so the photo of a contact cannot reach this code.

### `SyncStore.kt`

```kotlin
class SyncStore(dir: File) {
    fun region(): String                 // last obtained default region, "ES" if none
    fun saveRegion(region: String)
    fun dueAt(): Long?                   // next periodic sync (ms since epoch), null if never accepted
    fun saveDueAt(atMs: Long)
}
```

File `contact-sync.json` = `{"region":"US","due_at":1767600000000}`; written with `queue.writeAtomically`, read with
`try/catch (IOException, SerializationException)`; absent or unparsable → defaults. Writes swallow `IOException` (the value
stays in memory; losing it only costs one early sync). It holds nothing else: no name, number or photo (FR-LOCCONTACTS-021).

### `ContactsHttp.kt`

```kotlin
class ContactsHttp(private val http: OkHttpClient) {
    fun fetchRegion(api: HttpUrl, deviceId: String): String?     // null = not obtained
    fun send(api: HttpUrl, deviceId: String, body: String): Boolean   // true only on 200
}
```

Blocking, called on the IO dispatcher. Path segments `policies`, the id, `call`; `contacts`, the id, `sync`. `IOException`
(refused, timeout, TLS) → `null`/`false`. The response body is read only for the policy and never logged. OkHttp's own call
timeouts of the shared client apply ("no response" is a failure, FR-015).

### `ContactSync.kt` (the engine)

```kotlin
interface ContactSource { fun read(): List<RawContact> }    // may throw (SecurityException, null cursor, ...)

class ContactSync(
    clock: Clock,                       // location.Clock
    permissions: PermissionState,       // status.PermissionState; READ_CONTACTS
    source: ContactSource,
    network: ContactsNetwork,           // fun interface { suspend fun region(): String?; suspend fun send(body: String): Boolean }
    store: SyncStore,
    scope: CoroutineScope,              // application scope; tests give a TestScope
)
{
    fun serviceStarted()                // FR-010
    fun agendaChanged()                 // FR-011, FR-017
    fun networkAvailable()              // FR-016
}
```

`ContactsNetwork` is the seam between the engine and HTTP: the production implementation runs `ContactsHttp` with
`enrolment::sendingApi` and `deviceId()` inside `withContext(Dispatchers.IO)` (either `null` → `null`/`false`, so "not
enrolled" is an ordinary failure, FR-015); tests use the real `ContactsHttp` against MockWebServer with the same shape.
The engine uses `kotlinx.coroutines.delay` for every wait, so tests with `runTest` control time with the virtual clock;
`clock.nowMs()` is only used to compute due times and is set by tests in step with the virtual time.

State (all touched inside one `Mutex`, or only from one coroutine, never concurrently):

- `running: Boolean`, `again: Boolean`: one run at a time, extra reasons collapse into one (FR-014).
- `timer: Job?`: the single pending wake-up (debounce, retry or periodic). Arming replaces it.
- `retryPending: Boolean`, `backoffMs: Long` (30 000 start, doubled after each failure up to 1 800 000).

Operations:

- `serviceStarted()` → `request()`. It also cancels nothing else: a start sync is a plain reason.
- `agendaChanged()` → `arm(10_000)`: replaces whatever timer exists, including a retry or the periodic one, so the retry
  never also fires (FR-011, FR-017); when it fires → `request()`. A burst re-arms from each change (debounce).
- `networkAvailable()` → `if (retryPending) request()` (FR-016); otherwise nothing.
- `request()` → if `running` then `again = true` else launch `run()`. It cancels `timer` first (the run is the answer to
  whichever reason armed it).
- `run()` loop (`running = true`; `do { again = false; once() } while (again)`):
  1. `READ_CONTACTS` not granted → no read, no request, `retryPending = false`, re-arm the periodic wake-up (see below) and
     return (FR-018). The permission is checked at every run, including a retry that fires after a revocation.
  2. `region = network.region()`; non-null → `store.saveRegion(it)`; then `region = store.region()` (FR-009). The policy is
     requested before the agenda is read (TC-015) and on every run.
  3. Read: `try { source.read() } catch (e: Exception) { failure() }`, the exception and its message discarded unlogged
     (FR-020, FR-022). The read happens now, in this run, never from an earlier one (FR-013).
  4. `body = encodePhoto(buildPhoto(raw, region))`; `ok = network.send(body)`.
  5. `ok` → `backoffMs = 30 000`, `retryPending = false`, `store.saveDueAt(now + 24 h)`, arm the periodic wake-up at
     `now + 24 h` (FR-012, FR-015). Failure → if `again` is set the loop runs again at once and no retry is armed; otherwise
     `retryPending = true`, `arm(backoffMs)`, then `backoffMs = min(backoffMs * 2, 1_800_000)`. The first retry is at 30 s,
     then 60, 120, 240, 480, 960, 1800, 1800 (FR-015, TC-028). A failed run never moves `dueAt` (24 h counts from the last
     accepted sync, TC-023).
- Periodic wake-up: `arm(max(dueAt - now, 0))` where `dueAt = store.dueAt()`; with `dueAt == null` there is no periodic
  timer other than the start sync. When the periodic timer fires it calls `request()`. After a run that found no permission
  the wake-up is `arm(dueAt - now)` when `dueAt` is in the future, else `arm(24 h)`; it never changes the stored `dueAt`.
  At construction nothing is armed: `serviceStarted()` is the first reason after a process start (FR-010) and its run arms
  the next one.
- Retry timers do not survive process death: the next service start syncs (FR-010), so nothing is stored for them.
- An exception from anywhere in `run()` is caught and treated as a failure; the engine never throws into the caller
  (FR-022). `CancellationException` is rethrown.

The engine does not call or read anything of `LocationServiceCore`, the tracker, one-shot, offline queue, command channel or
kiosk, and its requests never enter `OfflineQueue` (FR-022, TC-040, TC-041). It writes no notification and sets no status.

### `AndroidContacts.kt` (not JVM-tested)

- `AndroidContactSource(context) : ContactSource`: `contentResolver.query(CommonDataKinds.Phone.CONTENT_URI,
  arrayOf(Phone.CONTACT_ID, Phone.DISPLAY_NAME, Phone.NUMBER), null, null, null)`. Exactly those three columns are
  requested (the contact id only groups numbers into a contact). A `null` cursor throws `IllegalStateException` (a failure,
  not an empty agenda, so permission or provider trouble never sends `{"contacts":[]}`, FR-018). Rows are grouped by contact
  id in memory into `RawContact`, which exists only for the duration of the run. Nothing is cached and no other column
  (email, notes, photo, address) is named anywhere in the source (TC-001 scans nothing here; it is the fake that proves it).
- `ContactObserver(context, onChange)`: a `ContentObserver` on `ContactsContract.Contacts.CONTENT_URI` (and, with
  `notifyForDescendants = true`, the whole contacts tree) that calls `contactSync.agendaChanged()`; `register()` and
  `unregister()` on `contentResolver`. Registration needs the permission; without it `register()` is still done (Android
  delivers nothing) and the engine's own permission check keeps the run empty.
- Production `ContactsNetwork` is built in `LocatorApplication` from `ContactsHttp(http)`.

### Wiring

- `LocatorApplication.onCreate`: after `sender`, builds `contactSync = ContactSync(WallClock, AndroidPermissionState(this),
  AndroidContactSource(this), network, SyncStore(filesDir), scope)` and registers
  `connectivity.onAvailable { contactSync.networkAvailable() }` once (the existing `Connectivity` cannot unregister, so it
  is not registered per service start).
- `LocationService.onCreate`: after the kiosk start, `app.contactSync.serviceStarted()` and
  `contactObserver = ContactObserver(this) { app.contactSync.agendaChanged() }.also { it.register() }`; `onDestroy`
  unregisters it. The engine itself lives in the application scope so a sync in flight is not cancelled when the service
  restarts. The call is non-blocking (it only launches a coroutine), so service start-up is not delayed (FR-022).

### `AndroidManifest.xml`

```xml
<uses-permission android:name="android.permission.READ_CONTACTS" />
```

No other permission (not `WRITE_CONTACTS`, not `READ_CALL_LOG`). The operator grants it with root:
`su -c pm grant com.jorge.locator android.permission.READ_CONTACTS`. The app never asks the person (FR-LOCCONTACTS-023).

## State and transitions

| Event | Calls | Effect |
| --- | --- | --- |
| Service start (also after boot or process death) | `serviceStarted` | One run now. |
| Agenda changed (observer) | `agendaChanged` | Timer set to 10 s; replaces any timer (debounce, retry, periodic); one run when it fires. |
| 24 h after the last accepted sync | periodic timer | One run. |
| Run fails | `run` | `retryPending`, timer at 30 s doubling to 30 min. |
| Network available | `networkAvailable` | With `retryPending`: one run now. Otherwise nothing. |
| Run accepted (`200`) | `run` | Backoff reset to 30 s, `dueAt = now + 24 h`, periodic timer armed. |
| Reason during a run | `request` | `again = true`; one more run when this ends. |

## Validation and errors

| Situation | Behaviour |
| --- | --- |
| No `READ_CONTACTS` | No read, no request, no retry; next reason (start, change, 24 h) checks again. |
| Source throws or null cursor | Failure: retry with backoff; no message leaves the engine. |
| Policy not `200`, not JSON, bad region | Region unchanged (stored one or `ES`); the sync goes on. |
| Not enrolled, no network, timeout, non-`200` sync | Failure, same backoff; nothing shown to the person. |
| Number not normalisable | That number is skipped; the others are sent. |
| More than 5000 entries | The first 5000 after sorting are sent. |
| Agenda empty or only invalid numbers | `{"contacts":[]}` is sent (permission granted). |
| Storage write fails | Value kept in memory; no crash. |

## Privacy

No `Log` call, `println` or exception message in the `contacts` package carries a name, number or body. The only strings
logged, if any, are fixed words ("sync failed"). `buildPhoto` and `normalizeE164` build messages from no input. The only
persisted data is `contact-sync.json` (region, `due_at`). `RawContact` and `Entry` lists are local to one run and are not
fields of any long-lived object.

## Concurrency

One run at a time (FR-014): `running` and `again` guard; `timer` is replaced, never added to. All engine state is changed
under one `Mutex` (or on a single-threaded dispatcher) so `agendaChanged` (observer thread), `networkAvailable` (network
callback thread) and `serviceStarted` (main thread) do not race. Blocking calls (`ContentResolver.query`, HTTP) run on
`Dispatchers.IO` inside `withContext`; the observer's callback only sets a timer. Time is read once per run for `dueAt`.

## Compatibility

minSdk 31. `READ_CONTACTS` is a runtime permission; Android 14 keeps a root `pm grant` across updates unless the app is
reinstalled. libphonenumber metadata loads on first use (hundreds of ms on a first call); the engine runs it on IO, so no
main-thread cost. Existing installs: one new file on first write; nothing to migrate. Rollback: remove the observer, the
permission and the package; `contact-sync.json` is inert.

## Files to change

| File | Change |
| --- | --- |
| `apps/locator/app/src/main/java/com/jorge/locator/contacts/PhoneNumbers.kt` | New: `normalizeE164`. |
| `apps/locator/app/src/main/java/com/jorge/locator/contacts/ContactPhoto.kt` | New: `RawContact`, `Entry`, `buildPhoto`, `encodePhoto`. |
| `apps/locator/app/src/main/java/com/jorge/locator/contacts/SyncStore.kt` | New: region and due time. |
| `apps/locator/app/src/main/java/com/jorge/locator/contacts/ContactsHttp.kt` | New: the two calls. |
| `apps/locator/app/src/main/java/com/jorge/locator/contacts/ContactSync.kt` | New: engine, `ContactSource`, `ContactsNetwork`. |
| `apps/locator/app/src/main/java/com/jorge/locator/contacts/AndroidContacts.kt` | New: source and observer. |
| `apps/locator/app/src/main/java/com/jorge/locator/LocatorApplication.kt` | Builds and exposes `contactSync`; network callback. |
| `apps/locator/app/src/main/java/com/jorge/locator/LocationService.kt` | Start sync; register/unregister the observer. |
| `apps/locator/app/src/main/AndroidManifest.xml` | `READ_CONTACTS`. |
| `apps/locator/app/src/test/java/com/jorge/locator/ManifestTest.kt` | `ALLOWED_PERMISSIONS` gains `READ_CONTACTS`; the cases that use it as the "forbidden" example (TC-159 and the like) switch to another forbidden permission. |
| `apps/locator/README.md` | Contacts-sync section, root command, checklist (FR-LOCCONTACTS-024). |

`apps/locator/app/build.gradle.kts` and `apps/locator/gradle/libs.versions.toml` already carry libphonenumber on `main` and
do not change here. `LocationServiceCore`, the tracker, one-shot, queue, command channel, kiosk, enrolment and the status
screen do not change.

## Test files

All under `apps/locator/app/src/test/java/com/jorge/locator/`. JUnit 4, `runTest`, `TemporaryFolder`, MockWebServer. A
shared `contacts/ContactsHarness.kt` (not a test file) provides `FakeContactSource` (list of raw contacts plus ignored extra
fields email, notes, photo, address; read counter and read order; can throw), a settable `Clock` kept in step with the test
scheduler's virtual time, `FakePermission`, a `ContactsNetwork` over the real `ContactsHttp` and a MockWebServer dispatcher
(policy and sync routes, answers set per call, hold/release for TC-026), a log capture, and `SyncStore` on a temporary
folder. Ids are `device-test-001`; names and numbers are the fake ones of the test cases.

| File | Test cases | Level |
| --- | --- | --- |
| `contacts/ContactPhotoTest.kt` | TC-001 to TC-010 | unit and integration |
| `contacts/PhoneNumbersTest.kt` | TC-011, TC-013, TC-014 | unit |
| `contacts/RegionTest.kt` | TC-012, TC-015, TC-016, TC-017, TC-018 | integration |
| `contacts/ContactTimingTest.kt` | TC-019, TC-020, TC-021, TC-022, TC-023, TC-024, TC-026, TC-027 | integration, virtual time |
| `contacts/ContactRetryTest.kt` | TC-025, TC-028 to TC-033 | integration, virtual time |
| `contacts/ContactPermissionTest.kt` | TC-034 to TC-037 | integration |
| `contacts/ContactPrivacyTest.kt` | TC-038, TC-039 | integration |
| `foreground/ContactCoexistenceTest.kt` | TC-040, TC-041, TC-042 | integration (service harness with a failing/in-flight/denied sync) |
| `ManifestTest.kt` (edited) | TC-043, TC-044 | unit |
| `contacts/ContactDocsTest.kt` | TC-045 | unit: reads `apps/locator/README.md` |
| `contacts/ContactFlowTest.kt` | TC-046, TC-047, TC-048 | flow with real HTTP |

Notes. TC-024: FR-LOCCONTACTS-012 counts 24 h from the last *accepted* sync, so a start sync accepted at t=10 h moves the
next periodic sync to 34 h. The case therefore arranges the restart at t=10 h so that the start sync is not accepted
(permission missing at that moment, or `503`) and checks that the persisted `due_at` from t=0 still fires at 24 h. The test
stage follows this reading; a different one needs the owner. TC-040 (b) and (c): the service harness gets a
`ContactSync` fake-wired through the same engine, never through the offline queue. Source scans (TC-045) resolve paths
from the `app` module working directory (`../README.md`).

## Requirement map

| TS | Covers | Statement |
| --- | --- | --- |
| TS-LOCCONTACTS-001 | FR-LOCCONTACTS-001, 002, 003, 019 | `AndroidContactSource` reads name and number only; `encodePhoto` has only `contacts`/`name`/`number`; empty list is `{"contacts":[]}`. |
| TS-LOCCONTACTS-002 | FR-LOCCONTACTS-004, 005, 006 | `buildPhoto`: trim, fallback to number, 100 code points, `distinct`, sort, 5000 cap. |
| TS-LOCCONTACTS-003 | FR-LOCCONTACTS-007, 008 | `normalizeE164` with libphonenumber, possible-length rule, E.164 regex check. |
| TS-LOCCONTACTS-004 | FR-LOCCONTACTS-009, 021 | Policy request before each read; region kept in `SyncStore`, `ES` default. |
| TS-LOCCONTACTS-005 | FR-LOCCONTACTS-010, 011, 012, 013 | `serviceStarted`, `agendaChanged` (10 s debounce), periodic 24 h after last accepted, read inside each run. |
| TS-LOCCONTACTS-006 | FR-LOCCONTACTS-014 | `running`/`again`: one run at a time; reasons collapse. |
| TS-LOCCONTACTS-007 | FR-LOCCONTACTS-015, 016, 017 | Backoff 30 s doubling to 30 min, reset on `200`; early retry on network; change supersedes retry. |
| TS-LOCCONTACTS-008 | FR-LOCCONTACTS-018 | Permission checked at every run; no read, no send, no retry. |
| TS-LOCCONTACTS-009 | FR-LOCCONTACTS-020, 021 | No data in logs or messages; `contact-sync.json` holds region and `due_at` only. |
| TS-LOCCONTACTS-010 | FR-LOCCONTACTS-022 | Engine isolated from tracking, queue, commands, kiosk; exceptions caught; never queued. |
| TS-LOCCONTACTS-011 | FR-LOCCONTACTS-023 | Manifest permission and `ManifestTest` allow-list. |
| TS-LOCCONTACTS-012 | FR-LOCCONTACTS-024 | `apps/locator/README.md` section and checklist. |

## Refactoring

None. `LocatorApplication` and `LocationService` gain a few lines each; `ManifestTest` changes only its allow-list and the
examples that used `READ_CONTACTS` as a forbidden permission. Risk low.

## Manual follow-ups

1. Run the README checklist on the reference device (contact with two numbers, delete a contact, change without network
   sent when it returns, `pm grant` of `READ_CONTACTS`, behaviour after reboot); the factory has no device. Sensitive
   change: human review before merge.
2. Granting `READ_CONTACTS` after install and after updates is deployment work (a later agent issue); until then it is
   the README command.
3. If the code stages cannot edit `apps/locator/README.md` (outside `app/src`), a human adds the section of
   FR-LOCCONTACTS-024; TC-045 is written against the required text and stays valid.
4. If `libs.libphonenumber` is not on the base branch when the code stages start, a human adds it (catalogue and
   `app/build.gradle.kts`); see Prerequisites.
