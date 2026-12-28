# Technical specification: locator high-frequency tracking in anti-theft mode

Functional specification: `functional.md` (this folder). Contract with the server: `contract.md` (this folder), the
only thing this side depends on. Origin: issue #146 (part of #122), with the owner's answers of 2026-12-28. Test cases:
`docs/changes/2026-12-26-2323-issue-146-122-rastrear-con-alta-frecuencia-mientr/testcases.md` (TC-027 to TC-072; TC-001
to TC-026 are the server's). Decisions: ADR 0005 (the service is always visible) and ADR 0006 (tracking has no
switch). Builds on `../locator-tracking/technical.md`, `../locator-high-accuracy/technical.md`,
`../locator-low-battery/technical.md`, `../tracking-status/technical.md`, `../command-websocket/technical.md` and the
call-policy command (`../locator-call-screening/technical.md`), all on `main`. Prerequisite #145 (the server's cycle,
`GET /anti-theft-status/{device}`) is on `main`: `server/src/anti_theft.rs` exists. Sensitive change (SOS-adjacent,
background location): human review required.

No new dependency (OkHttp, kotlinx.serialization and coroutines are in use). No new permission (FR-ATTRACK-018).

## Tiers

| Tier | Change |
| --- | --- |
| Locator domain, new package `antitheft` | `AntiTheftState`, strict parser, `AntiTheftStore` (persistent known state), `AntiTheftHttp` (the query), `AntiTheft` (query + save + notify, the command handler), `AntiTheftSource` seam, pure mode rule. |
| Locator domain (`tracking`) | `RequestKind.GPS`; `Tracker` gains a high-frequency state entered through `setHighFrequency()`; `trackingStateOf()` gains the `anti_theft` value; `TrackingState.ANTI_THEFT`. |
| Locator foreground core (`foreground`) | `LocationServiceCore` follows the known state, the expiry and the battery, decides the mode, tells the tracker, and reports the state change. The notification code is not touched. |
| Locator command channel (`commands`) | `ANTI_THEFT_CHANGED` handled like `UPDATE_CALL_POLICY`; a query on every connection open. |
| Locator Android adapters (`service`, `LocationService`, `LocatorApplication`) | `AndroidTrackingLocation` maps `GPS` to the platform `gps` provider; the application builds the store, the query and `AntiTheft`; the service wires them. |
| Locator queue | Not affected: points are fixes without sample and the state is a sample, as today; `WireTracking.state` is a free string. |
| Locator UI, manifest | Not affected (no status-screen control, no permission). |
| Server, panel | Not affected here: the other side of `contract.md` (`../anti-theft-mode/technical.md`, `../tracking-status/technical.md`). |
| Agent | Not affected. |
| CI | Not affected: `assembleDebug lintDebug testDebugUnitTest` already runs. |

## Technical requirements

| ID | FR | Requirement |
| --- | --- | --- |
| TS-ATTRACK-001 | FR-ATTRACK-001, -005, -006 | `data class AntiTheftState(val active: Boolean, val endsAt: Long?)`, `AntiTheftState.NONE = AntiTheftState(false, null)`, `fun isActiveAt(nowMs: Long): Boolean = active && endsAt != null && endsAt > nowMs`. `parseAntiTheftState(text: String): AntiTheftState?` accepts a JSON object with a boolean `active` and an `ends_at` that is an integer (no fraction, no string) or `null`, both keys present; anything else gives `null` (a failed query). Unknown keys are ignored. |
| TS-ATTRACK-002 | FR-ATTRACK-025, -006 | `AntiTheftHttp(http: OkHttpClient).fetch(api: HttpUrl, deviceId: String): AntiTheftState?`: `GET {api}/anti-theft-status/{deviceId}`; `200` and a parsable body → the state; every other status, `IOException`, or unparsable body → `null`. Blocking; no retry. Same shape as `CallPolicyHttp`. |
| TS-ATTRACK-003 | FR-ATTRACK-028 | `AntiTheftStore(dir: File)`: file `anti-theft.json` in `files/`, `{"active":…,"ends_at":…}` written with `writeAtomically`; `load()` gives the saved state, or `NONE` when the file is missing, unreadable or not the shape; `save(state)` ignores an `IOException` (kept in memory by `AntiTheft`). It survives the death of the process and a reboot. Only a valid `200` answer is ever saved. |
| TS-ATTRACK-004 | FR-ATTRACK-025, -026, -028 | `class AntiTheft(store, fetch: suspend () -> AntiTheftState?, scope: CoroutineScope) : AntiTheftSource, AntiTheftCommandHandler`. `known` starts as `store.load()`. `suspend fun refresh(): Boolean` runs under a `Mutex`: `fetch()` (exceptions other than cancellation count as `null`); `null` → `false`, nothing changes and nothing is saved; a state → `known = it`, `store.save(it)`, call the listener, `true`. `statusChanged() = refresh()` (the `ANTI_THEFT_CHANGED` handler, `true` → ack `ok`). `start(onChange)` stores the listener, launches `scope.launch { refresh() }` (the query at service start, FR-ATTRACK-025.2) and returns `known`; `stop()` drops the listener. The same mutex serialises the query of a command and the query of a connection open. |
| TS-ATTRACK-005 | FR-ATTRACK-025 | Moments of the query, and only these: (1) `CommandChannel` receives `ANTI_THEFT_CHANGED` → `antiTheft.statusChanged()` at once (`carryOut`, no wait); (2) `AntiTheft.start()`, called by the core once per run (when the service goes from `STOPPED` to running, by shell command, boot or restart after a kill); (3) `Listener.onOpen` of the command connection, after `acks.flush` and before `acks.pending`, calls `antiTheft?.statusChanged()` (the same `refresh()`), also on every reconnection; so the known state is fresh before the pending commands run. No timer, no query from `checkPeriodically`, the expiry job or the battery. A failed query is not retried. A boot-time pending `ANTI_THEFT_CHANGED` therefore costs two queries (open and command): accepted, both are idempotent. |
| TS-ATTRACK-006 | FR-ATTRACK-026 | `CommandChannel` gains `@Volatile var antiTheft: AntiTheftCommandHandler?`, `const val ANTI_THEFT_CHANGED = "ANTI_THEFT_CHANGED"` and the branch `ANTI_THEFT_CHANGED -> antiTheft?.statusChanged() ?: false` in `carryOut`. `interface AntiTheftCommandHandler { suspend fun statusChanged(): Boolean }` next to `CallPolicyCommandHandler`. The ack (`ok` / `error`), its path (connection, else HTTP), and the "same `id` again repeats the first ack without running" rule are the existing `carryOut` / `DoneCommands` ones; nothing new. |
| TS-ATTRACK-007 | FR-ATTRACK-001, -005, -022, -024 | Pure rule in `antitheft/AntiTheftMode.kt`: `const val HIGH_FREQUENCY_MIN_PCT = 5`; `fun batteryTooLow(battery: Battery?) = battery != null && !battery.charging && battery.level < HIGH_FREQUENCY_MIN_PCT` (an unreadable battery is not low); `fun highFrequencyAt(state: AntiTheftState, battery: Battery?, nowMs: Long) = state.isActiveAt(nowMs) && !batteryTooLow(battery)`. 15 % / 20 % (`reducedAfter`) are untouched and still decide `reduced`. |
| TS-ATTRACK-008 | FR-ATTRACK-001 to -005, -007, -022, -023, -028 | `LocationServiceCore` gains parameter `antiTheft: AntiTheftSource = NoAntiTheft` (after `battery`, before `onReport`; the default is an object that is always `NONE` and never queries, so existing harnesses compile), fields `known: AntiTheftState`, `lastBattery: Battery?`, `highFrequency = false`, `watchingAntiTheft = false`, `expiry: Job?`. `watchAntiTheft()` (idempotent per run, called right after `watchBattery()` in `onBootOrRestart()` and `onFixStart()`): `known = antiTheft.start { state -> scope.launch { onAntiTheft(state) } }` (the listener hops onto the core scope), then `applyMode(initial = true)`. `onAntiTheft(state)`: ignored when `STOPPED`; `known = state`; `applyMode()`. `applyMode()`: `next = highFrequencyAt(known, lastBattery, clock.nowMs())`; when `next != highFrequency`: `highFrequency = next`, `tracker.setHighFrequency(next)`, `reportIfChanged()` (not on the initial call, where the start sample reports it); then re-arm `expiry`. `expiry`: cancel the old job; when `known.isActiveAt(now)`, launch `delay(known.endsAt - now); applyMode()`. So at exactly `ends_at` the mode is left with no network and no request to the server (FR-ATTRACK-002), and the same `ends_at` again re-arms an equal timer without touching the request (FR-ATTRACK-004). `checkPeriodically()` also calls `applyMode()` every 30 s, so a device clock jump is corrected within 30 s. `stop()` cancels `expiry`, calls `antiTheft.stop()`, sets `watchingAntiTheft = false`, `highFrequency = false`, `known = NONE`. |
| TS-ATTRACK-009 | FR-ATTRACK-022, -023, -024 | The battery: `watchBattery()` stores `lastBattery = current`; `onBattery(now)` stores `lastBattery = now` first (before the existing early return), then does the existing reduced-mode work, then `applyMode()` when not `STOPPED`. So a change of level or charge switches between high frequency and reduced at once, with no location reading, and the 15 % / 20 % mode keeps being evaluated during the activation (the notification text, FR-ATTRACK-024, and the mode on leaving). The first `applyMode()` uses `lastBattery` from `watchBattery()`, which runs first. |
| TS-ATTRACK-010 | FR-ATTRACK-008, -029 | `RequestKind` gains `GPS`. `Tracker` opens its high-frequency request as `ActiveRequest(if (playServices) RequestKind.HIGH else RequestKind.GPS, HIGH_FREQUENCY_INTERVAL_MS = 30_000L, 0.0)` (no `minIntervalMs`). `AndroidTrackingLocation.toFusedRequest()` already gives `PRIORITY_HIGH_ACCURACY`, `setWaitForAccurateLocation(false)`, `intervalMs` 30 000 and distance 0 for `HIGH`; the platform branch picks the provider by kind: `GPS` → `LocationManager.GPS_PROVIDER` with `QUALITY_HIGH_ACCURACY`, anything else keeps `NETWORK_PROVIDER` with `QUALITY_BALANCED_POWER_ACCURACY`. The pure `internal fun platformProviderOf(kind: RequestKind): String` and `platformQualityOf(kind)` hold the mapping so it is unit-testable. Only `Tracker.setHighFrequency` and `start()` in high-frequency ever build a `GPS` request. |
| TS-ATTRACK-011 | FR-ATTRACK-007, -008, -009, -010, -011, -014 | `Tracker`: new `State.HIGH_FREQ`, field `highFrequency = false`. `setHighFrequency(on)`: no-op when equal; `highFrequency = on`; in `OFF` only the flag changes (`start()` then enters it). Enter (from `MOVING`, `STOPPING` or `STILL`): cancel `noMovement` and `stopTimeout`, `active?.close()`, `state = HIGH_FREQ`, `openHighFrequency()` (one request, readings to `onHighFrequencyReading`), clear `stillSince` (call `onStillChange()` when it was set). Leave (`on = false` while `HIGH_FREQ`): `active?.close()`, `state = MOVING`, `openMoving()` (current reduced flag), `armNoMovement()`; so the count starts at the leave and one request exists at every instant (FR-ATTRACK-007). `start()` from `OFF` enters `HIGH_FREQ` directly when the flag is set (no moving request is opened first), keeps the passive subscription and `tryRecognition()`, and does not `armNoMovement()`. `onHighFrequencyReading(r)`: ignored unless `state == HIGH_FREQ` and `r.isValidPoint()`; every valid reading is stored (`store`), also within 50 m of `last` (FR-ATTRACK-010). `onFarReading` is unchanged, so a passive reading is stored only at 50 m or more from `last` and never touches the request (FR-ATTRACK-011); `onActivity` does nothing in `HIGH_FREQ` (no stop point, no resume, no 10 min count, FR-ATTRACK-009); `setReduced` in `HIGH_FREQ` only sets the flag; `stop()` also clears `highFrequency`. |
| TS-ATTRACK-012 | FR-ATTRACK-012, -027 | A stored point is `onPoint(fix)` → `QueueSender.enqueue(fix)`: a queue item that is a fix without sample with its own client id, sent at once with network, kept offline otherwise and sent without duplicates when the network returns (FR-TRACKING-013 to -015). Unchanged code; the 60 s bound (FR-ATTRACK-027) is the sum of the push, the query, the opening of the request and this immediate attempt. |
| TS-ATTRACK-013 | FR-ATTRACK-030, FR-TRKSTATUS-024 | `TrackingState.ANTI_THEFT = "anti_theft"`. `trackingStateOf(location, highFrequency, reduced, stillSince)`: `!location` → `no_permission`; `highFrequency` → `anti_theft`; `reduced` → `reduced`; `stillSince != null` → `still(since)`; else `moving`. The core passes its `highFrequency` (false when the battery is under 5 % unplugged, so `reduced` shows). `applyMode()` calls `reportIfChanged()` after the change, so the sample of entering and of leaving is produced at once (inside the 1 min of FR-TRKSTATUS-012); `reportState()` at boot already carries it (TS-TRKSTATUS-014). `still` is never produced in `HIGH_FREQ` because `stillSince` is cleared on entering and no stop point opens. A battery change inside the same shown state produces nothing (`trackingState() == lastSent`). |
| TS-ATTRACK-014 | FR-ATTRACK-014, -015, -016 | No intent action or extra, setting, notification action or status-screen control reads or writes `known`, `highFrequency` or the tracker's flag; `LocationServiceCore` has no public member that sets them (`onAntiTheft` is private, reached only through the `AntiTheftSource` listener); `StartIntent` extras are never read. `notification()`, `notificationText()`, `foreground()`, `onDismissed()` and `ended()` are not edited: the text still depends on `state` and `reduced` only, so entering or leaving never calls `surface.show` or `startForeground`. The one-shot (`OneShot`, `requestFix`, `onFixStart`) is not edited and never calls `setHighFrequency`; its report is not given to `onPoint`, and the high-frequency request is not closed by it. No code stops or pauses continuous tracking on entering or leaving (ADR 0006). |
| TS-ATTRACK-015 | FR-ATTRACK-017 | No log call is added (`Tracker`, `LocationServiceCore`, `AntiTheft*`, `CommandChannel`); `LogPrivacyTest` keeps capturing `System.out`/`System.err`. A log, if one is added, may name only the mode, the reason and `ends_at`. |
| TS-ATTRACK-016 | FR-ATTRACK-018 | `AndroidManifest.xml` is not edited; `ManifestTest` asserts the literal list of `uses-permission` of `main` (TC-069). |
| TS-ATTRACK-017 | FR-ATTRACK-019, -020 | JVM tests through `TrackingHarness` extended as in "Test files"; virtual time only; example values (`T0`, `Pk` grid, `Mock` names) of the test cases. |
| TS-ATTRACK-018 | FR-ATTRACK-021 | `apps/locator/README.md`: a section "Anti-theft high-frequency tracking" and the checklist steps of TC-072. |

## Components

All under `apps/locator/app/src/main/java/com/jorge/locator/`.

### `antitheft/AntiTheft.kt` (new)

```kotlin
data class AntiTheftState(val active: Boolean, val endsAt: Long?) {
    fun isActiveAt(nowMs: Long): Boolean = active && endsAt != null && endsAt > nowMs
    companion object { val NONE = AntiTheftState(false, null) }
}

/** What the core needs: the known state and its changes. */
interface AntiTheftSource {
    /** Follows the state: returns the known one now and asks the server once, in the background. */
    fun start(onChange: (AntiTheftState) -> Unit): AntiTheftState
    fun stop()
}

object NoAntiTheft : AntiTheftSource {
    override fun start(onChange: (AntiTheftState) -> Unit) = AntiTheftState.NONE
    override fun stop() = Unit
}

class AntiTheft(
    private val store: AntiTheftStore,
    private val fetch: suspend () -> AntiTheftState?,
    private val scope: CoroutineScope,
) : AntiTheftSource, AntiTheftCommandHandler {
    private val mutex = Mutex()
    @Volatile private var listener: ((AntiTheftState) -> Unit)? = null
    @Volatile var known: AntiTheftState = store.load()
        private set

    override fun start(onChange: (AntiTheftState) -> Unit): AntiTheftState {
        listener = onChange
        scope.launch { refresh() }
        return known
    }
    override fun stop() { listener = null }
    override suspend fun statusChanged(): Boolean = refresh()

    /** `true` when a valid answer was obtained, saved and told; `false` leaves everything as it was. */
    suspend fun refresh(): Boolean = mutex.withLock {
        val state = try { fetch() } catch (e: CancellationException) { throw e } catch (e: Exception) { null }
        if (state == null) return false
        known = state
        store.save(state)
        listener?.invoke(state)
        true
    }
}
```

`AntiTheftHttp`, `AntiTheftStore` and `parseAntiTheftState` are in `antitheft/AntiTheftHttp.kt`,
`antitheft/AntiTheftStore.kt` and `antitheft/AntiTheft.kt` as in TS-ATTRACK-001 to -003; `AntiTheftMode.kt` holds
TS-ATTRACK-007. `AntiTheftCommandHandler` is declared in `commands/CommandChannel.kt` with the other handlers.

### `tracking/Tracker.kt`

Class comment gains: "In high-frequency tracking (anti-theft) one request of 30 s, 0 m, high accuracy (GPS provider
without Play services) stores every reading, quiet or moving, until [setHighFrequency] leaves it." Sketch:

```kotlin
private enum class State { OFF, MOVING, STOPPING, STILL, HIGH_FREQ }
private var highFrequency = false

fun start() {
    if (state != State.OFF) { tryRecognition(); return }
    passive = subscribe(location::listenPassive, { passive }, ::onFarReading)
    if (highFrequency) { state = State.HIGH_FREQ; openHighFrequency() } else { state = State.MOVING; openMoving() }
    tryRecognition()
    if (!highFrequency) armNoMovement()
    if (!recognizing && playServices) launchRecognitionCheck()
}

fun setHighFrequency(on: Boolean) {
    if (on == highFrequency) return
    highFrequency = on
    when {
        state == State.OFF -> Unit
        on -> enterHighFrequency()
        state == State.HIGH_FREQ -> { active?.close(); state = State.MOVING; openMoving(); armNoMovement() }
    }
}

private fun enterHighFrequency() {
    noMovement?.cancel(); noMovement = null
    stopTimeout?.cancel(); stopTimeout = null
    active?.close()
    state = State.HIGH_FREQ
    openHighFrequency()
    if (stillSince != null) { stillSince = null; onStillChange() }
}

private fun openHighFrequency() {
    val request = ActiveRequest(if (playServices) RequestKind.HIGH else RequestKind.GPS, HIGH_FREQUENCY_INTERVAL_MS, 0.0)
    active = subscribe({ location.request(request, it) }, { active }, ::onHighFrequencyReading)
}

private fun onHighFrequencyReading(reading: Reading) {
    if (state != State.HIGH_FREQ || !reading.isValidPoint()) return
    store(reading)
}
```

`stop()` adds `highFrequency = false`. In the existing `start()` the passive subscription moves before the first
request; this changes nothing observable (both are opened synchronously). `HIGH_FREQUENCY_INTERVAL_MS = 30_000L` joins
the companion constants. The recognition callback `onActivity` has no branch for `HIGH_FREQ`, so it does nothing there.
The `ordering` of `stillSince = null` before `onStillChange()` follows `resume()`.

### `tracking/TrackingLocation.kt`, `tracking/TrackingStatus.kt`, `location/Report.kt`

`enum class RequestKind { BALANCED, NETWORK, HIGH, GPS }` (doc: `GPS` goes to the platform `gps` provider, only in
high-frequency tracking without Play services). `trackingStateOf(location, highFrequency, reduced, stillSince)` as
TS-ATTRACK-013 (the two existing callers are updated). `TrackingState.ANTI_THEFT`.

### `foreground/LocationServiceCore.kt`

As TS-ATTRACK-008 and -009. Sketch:

```kotlin
private fun watchAntiTheft() {
    if (watchingAntiTheft) return
    watchingAntiTheft = true
    known = antiTheft.start { state -> scope.launch { onAntiTheft(state) } }
    applyMode(initial = true)
}

private fun applyMode(initial: Boolean = false) {
    val next = highFrequencyAt(known, lastBattery, clock.nowMs())
    if (next != highFrequency) {
        highFrequency = next
        tracker.setHighFrequency(next)
        if (!initial) reportIfChanged()
    }
    armExpiry()
}
```

`trackingState()` passes `highFrequency`. `onBootOrRestart()`: `watchBattery(); watchAntiTheft()` before
`state = IDLE; foreground(); tracker.start(); reportState()`. `onFixStart()`: `watchBattery(); watchAntiTheft()` before
`foreground()`. A start in a state with no notification permission stops the service before either runs (existing
guard), so nothing is queried then.

### `commands/CommandChannel.kt`

`AntiTheftCommandHandler`, `antiTheft` property, `ANTI_THEFT_CHANGED` constant and branch (TS-ATTRACK-006), and in
`Listener.onOpen`, after `acks.flush` and before the pending list: `antiTheft?.statusChanged()` (TS-ATTRACK-005). The
pending commands of the list then run in list order, each carried out and acked before the next one
(`carryOutAndAck`), so a command after a held `ANTI_THEFT_CHANGED` is acked by HTTP once the connection dropped.

### `service/AndroidTrackingLocation.kt`

The platform branch: `val provider = platformProviderOf(request.kind)` and `.setQuality(platformQualityOf(request.kind))`;
`platformProviderOf(GPS) = LocationManager.GPS_PROVIDER`, every other kind `NETWORK_PROVIDER`. The `guarded` wrapper
already turns a `SecurityException` / `IllegalArgumentException` (provider missing or location off) into a request that
delivers nothing; the tracking then simply has no readings until Android serves the provider.

### `LocatorApplication.kt`, `LocationService.kt`

`LocatorApplication` builds, after `enrolment`: `val antiTheftHttp = AntiTheftHttp(http)` and
`antiTheft = AntiTheft(AntiTheftStore(filesDir), { withContext(Dispatchers.IO) { val api = enrolment.sendingApi(); val id =
deviceId(); if (api == null || id == null) null else antiTheftHttp.fetch(api, id) } }, scope)` (`lateinit var antiTheft`).
`LocationService.onCreate()` passes `app.antiTheft` to the core and sets `app.commands.antiTheft = app.antiTheft` before
`start()`; `onDestroy()` sets it to `null` and the core's `stop()` drops the listener. Nothing else in the service
changes (no new notification code).

## Data flow

1. Panel activates → server commits the activation and `ANTI_THEFT_CHANGED` → pushed over the connection.
2. `CommandChannel.execute` → `carryOut` → `AntiTheft.refresh()` → `GET /anti-theft-status/{device}` → `known` saved →
   listener → core scope `onAntiTheft` → `applyMode()` → `tracker.setHighFrequency(true)` → one 30 s request → every
   reading is a point → `QueueSender.enqueue(fix)` → batch `POST /telemetry/{device}`; the state sample goes the same way.
3. Ack `ok` goes over the connection (else HTTP). `DoneCommands` records it.
4. End: `expiry` fires at `ends_at` (or a newer answer arrives) → `applyMode()` → `setHighFrequency(false)` → moving
   request and the no-movement count; the sample with the new state.

## Validation and errors

| Situation | Behaviour |
| --- | --- |
| Query `401`, `5xx`, network error, body without `active` boolean or `ends_at` integer/`null`, broken JSON | `refresh()` is `false`; `known` and the saved file unchanged; ack `error`; no retry; the mode keeps following the known `ends_at` (FR-ATTRACK-006). |
| `active: true`, `ends_at <= now` | Saved as received; `isActiveAt` is false, so no entry and, if inside, exit. |
| `active: true`, `ends_at: null` (the server never sends it) | Valid by the parser; never active (`endsAt == null`). |
| Saved file missing, truncated or another shape | `NONE`: normal tracking. |
| Saved `ends_at` already past at start | Normal tracking (or reduced by the battery), FR-ATTRACK-028. |
| Device clock moved backwards or forwards | The expiry job fires on the delay set when armed; `checkPeriodically` re-evaluates every 30 s, so the error lasts at most 30 s after the next evaluation. |
| Battery unreadable | Not low: high frequency (FR-ATTRACK-022). |
| No Google Play services | `GPS` request; provider missing or location off: no readings (no crash). |
| Service stopped during a query | The result is saved; the listener is gone, nothing else happens. |
| Permission to locate revoked while in the mode | `trackingStateOf` gives `no_permission`; the request delivers nothing (`guarded`), as for any tracking. |

## Persistence

New file `files/anti-theft.json` (`active`, `ends_at`, no coordinates, no device data), written atomically, replaced on
every valid answer. No migration. Nothing else persists the mode: `highFrequency` is recomputed at every start from the
saved state, the clock and the battery. Data at risk: none. Rollback: an older build ignores the file.

## Concurrency

Core, tracker, listener hop and the expiry job run on the core scope (main); the query runs on IO inside
`AntiTheft.refresh` under one mutex, so two queries (command and connection open) never overlap and the later answer
wins. `known` is `@Volatile` and written under the mutex. The command channel's own scope calls `refresh()` from
another thread; the result reaches the core only through `scope.launch`. A late reading of a closed request is dropped by
the existing `current() === sub` check, which also guarantees no point is lost or duplicated when a renewal arrives
(the request is not touched).

## Compatibility

- minSdk 31: `LocationManager.GPS_PROVIDER` and `LocationRequest.QUALITY_HIGH_ACCURACY` exist on API 31. Reference
  device: Android 14.
- The wire is only additive (`contract.md`): a server without the command never sends it; a locator that does not
  know the type would ack `error`.
- A server older than #145 answers `404` to the query: a failed query, tracking stays normal.
- Existing harnesses keep compiling: `antiTheft` has a default and `trackingStateOf` is updated in its two callers.

## Files to change

| File | Change |
| --- | --- |
| `apps/locator/app/src/main/java/com/jorge/locator/antitheft/AntiTheft.kt` (new) | `AntiTheftState`, parser, `AntiTheftSource`, `NoAntiTheft`, `AntiTheft`. |
| `apps/locator/app/src/main/java/com/jorge/locator/antitheft/AntiTheftHttp.kt` (new) | The query. |
| `apps/locator/app/src/main/java/com/jorge/locator/antitheft/AntiTheftStore.kt` (new) | Saved known state. |
| `apps/locator/app/src/main/java/com/jorge/locator/antitheft/AntiTheftMode.kt` (new) | `HIGH_FREQUENCY_MIN_PCT`, `batteryTooLow`, `highFrequencyAt`. |
| `apps/locator/app/src/main/java/com/jorge/locator/tracking/Tracker.kt` | `HIGH_FREQ` state, `setHighFrequency()`, high-frequency request and reading, constant. |
| `apps/locator/app/src/main/java/com/jorge/locator/tracking/TrackingLocation.kt` | `RequestKind.GPS`. |
| `apps/locator/app/src/main/java/com/jorge/locator/tracking/TrackingStatus.kt` | `highFrequency` parameter and priority. |
| `apps/locator/app/src/main/java/com/jorge/locator/location/Report.kt` | `TrackingState.ANTI_THEFT`. |
| `apps/locator/app/src/main/java/com/jorge/locator/foreground/LocationServiceCore.kt` | Mode, expiry, battery, wiring (TS-ATTRACK-008, -009, -013). |
| `apps/locator/app/src/main/java/com/jorge/locator/commands/CommandChannel.kt` | Handler, command branch, query on open. |
| `apps/locator/app/src/main/java/com/jorge/locator/service/AndroidTrackingLocation.kt` | `gps` provider by kind. |
| `apps/locator/app/src/main/java/com/jorge/locator/LocatorApplication.kt`, `.../LocationService.kt` | Build and wire `AntiTheft`. |
| `apps/locator/README.md` | TS-ATTRACK-018 (see follow-ups). |

`AndroidManifest.xml`, the notification code, `OneShot`, the queue, the status screen and Gradle do not change.

## Test files

All under `apps/locator/app/src/test/java/com/jorge/locator/`. JUnit 4, `runTest`, virtual time, `TemporaryFolder`,
`MockWebServer`. The tests that need the mode use `TrackingHarness` extended as below.

| File | Test cases | Level |
| --- | --- | --- |
| `antitheft/HighFrequencyEntryExitTest.kt` (new) | TC-027, TC-041, TC-042, TC-043, TC-044, TC-045, TC-046 | integration (JVM) |
| `antitheft/AntiTheftNoticeTest.kt` (new) | TC-028, TC-029, TC-030, TC-031, TC-032, TC-033, TC-034 | integration (JVM, WebSocket and HTTP) |
| `antitheft/HighFrequencyPointsTest.kt` (new) | TC-035, TC-036, TC-037, TC-038, TC-039, TC-040 | integration (JVM) |
| `antitheft/AntiTheftStoredStateTest.kt` (new) | TC-047, TC-048, TC-049, TC-050, TC-063 | integration (JVM) |
| `antitheft/HighFrequencyBatteryTest.kt` (new) | TC-051, TC-052, TC-053, TC-054, TC-055, TC-056 | integration (JVM) |
| `antitheft/HighFrequencyGpsTest.kt` (new) | TC-057, TC-058, TC-059 | integration (JVM, no Play services) |
| `service/PlatformProviderMappingTest.kt` (new) | TC-057, TC-059 (mapping of `GPS` and the other kinds) | unit (JVM) |
| `antitheft/HighFrequencyStatusTest.kt` (new) | TC-060, TC-061, TC-062, TC-064 | integration (JVM) |
| `antitheft/HighFrequencyDiscreetTest.kt` (new) | TC-065, TC-066, TC-067 | integration (JVM) |
| `tracking/LogPrivacyTest.kt` | TC-068 (added) | integration (JVM), `System.out`/`System.err` captured |
| `ManifestTest.kt` | TC-069 (added) | unit (JVM) |
| `antitheft/AntiTheftSuiteTest.kt` (new) | TC-070, TC-071 (greps of the test sources and examples) | unit (JVM) |
| `antitheft/AntiTheftDocsTest.kt` (new) | TC-072 | unit (document check) |
| `TrackingHarness.kt` (`tracking/`) | — | gains `antiTheft` wiring: `AntiTheft(AntiTheftStore(dir), fetch over `OkHttpClient` to the `MockWebServer`, scope)` passed to the core; `knownState(active, endsAt)` writes the file before `restartInNewProcess()`; `channel` (a `CommandChannel` over the same server with `antiTheft` set, `DoneCommands(dir)`) with `openConnection()`, `pushCommand(id)`, `dropConnection()`; `statusQueries` (count of `GET /anti-theft-status/` requests); `HIGH_FREQ` helpers `ActiveRequest.isHighFrequency(kind = HIGH)` = kind, `intervalMs == 30_000`, `minDistanceM == 0.0`, `minIntervalMs == null`. |
| `Fakes.kt` | — | `FakeTrackingLocation` records `GPS` requests and has `var forbidGps = false` (a `GPS` request then fails the test), `opened`/`closed` counters per request. `FakeBatteryMonitor` unchanged. |
| `queue/QueueHarness.kt` (`ScriptedServer`) | — | scripts `GET /anti-theft-status/{device}` (a queue of `(code, body)`), `GET /commands/{device}` and the `/ws/{device}` upgrade with a server-side `WebSocket` the test pushes to and reads acks from. |

Notes:

- TC-027, TC-043, TC-044 check "no reading" with `FakeTrackingLocation.opened/closed` (one open, zero close on a renewal).
- TC-031: the seven answers are scripted, one run each; the harness asserts the saved `anti-theft.json` bytes are unchanged.
- TC-032, TC-033: `statusQueries` counts; 1 hour of virtual time is `at(3_600_000)`.
- TC-034: the server side of the test pushes the command at `T`; the first `POST /telemetry` with a fix is asserted at
  most `T + 60_000` in virtual time (exact `+60_000` passes, `+61_000` fails by construction of the readings).
- TC-047, TC-048: "dead process" is `restartInNewProcess()` (existing) over the same `files` directory; the store is
  the file, so nothing else is shared.
- TC-051 to TC-055: `battery(level, charging)` of the harness; "one active request" is `maxActiveOpen <= 1` of the fake.
- TC-066, TC-067: `FakeNotificationSurface` records every `startForeground` and `show`; the assertion is equality of
  the whole recorded notification (id, channel, text, actions) before and after, and the forbidden strings are searched
  in every recorded text and the channel name.
- TC-069: the literal list in the test is the one on `main` at this change.
- TC-070: a test greps the sources of `src/test/.../antitheft` for `Thread.sleep` and `System.currentTimeMillis`.
- TC-071: the same suite checks that test and example coordinates are on the fake `Pk` grid and that no hostname or
  fingerprint-like string appears.
- Server-side TCs (TC-001 to TC-026) are in `../anti-theft-mode/technical.md` and `../tracking-status/technical.md`.

## Refactoring

`trackingStateOf` gains a parameter and the tracker's `start()` opens the passive subscription before the first request:
both behaviour-preserving, needed by this change only. Risk low: the existing tracking tests cover the unchanged path
(`HighMovingTest`, `StillTest`, `TrackingStatusScenarios`). Nothing unrelated is refactored.

## Manual follow-ups

1. The code stages may edit only `src/**` and `tests/**` of the component, but this change also edits
   `apps/locator/README.md` (TS-ATTRACK-018). A human must allow it or apply it; `AntiTheftDocsTest` (TC-072) fails
   until the README is updated.
2. Run the manual checklist of TC-072 on the reference device before deployment: cadence at 30 s, first point within
   60 s, `dumpsys location`, the notification text, and the stop after the stop point. There is no verify stage.
3. Human review (SOS-adjacent, background location): the 5 % threshold, the `gps` provider without Play services, the
   expiry by the device's clock, and that the notification never changes.
4. The 30 s interval and the 5 % are constants (`Tracker.HIGH_FREQUENCY_INTERVAL_MS`, `HIGH_FREQUENCY_MIN_PCT`); tuning
   them after the battery measurement is out of scope.
