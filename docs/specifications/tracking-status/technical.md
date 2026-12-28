# Technical specification: tracking state in the panel

Functional specification: `functional.md` (this folder). Origin: issue #86 (parent #79, decision Q10). Use cases:
`docs/use-cases/tracking-status/` (UC-TRKSTATUS-001 to UC-TRKSTATUS-006). Test cases:
`docs/changes/2026-12-03-1156-issue-86-79-server-y-locator-estado-del-rastreo/testcases.md` (TC-251 – TC-280).
Decisions: ADR 0003 (device identity by fingerprint, unchanged), ADR 0006 (tracking has no switch; the state is only
reported, never set). Builds on `../telemetry-batch/technical.md` (#13), `../device-status/technical.md` (#15),
`../locator-tracking/technical.md` (#83, #100) and `../locator-low-battery/technical.md` (#85), and amends them as
listed in "Amended technical requirements".

**Hard to undo**: this change adds a schema migration (see "Migration"), so the merge is left to a human.

## Prerequisites

None missing. #83 and #100 (`Tracker`, stop point, no-movement timer) and #85 (`BatteryMonitor`, reduced mode) are
merged on `main` (PR #97, PR #101, PR #104). #13 (batch intake, `samples` table) and #15 (`GET /status/{device}`, status
block) are on `main`.

No new dependency: server `serde`, `serde_json`, `sqlx`; locator `kotlinx.serialization`, coroutines. No new Android
permission or API.

## Tiers

| Tier | Change |
| --- | --- |
| Server batch parsing (`telemetry/batch.rs`) | `Sample` gains the optional `tracking`, validated by FR-TRKSTATUS-003. |
| Server device API (`telemetry.rs`) | The sample insert stores the two new columns. Identity check, transaction, last contact and response body unchanged. |
| Server persistence | One migration adds `samples.tracking_state` and `samples.tracking_since` (nullable). |
| Server panel API (`status.rs`) | The status query reads the two columns; `sample` serialises `tracking` when present. |
| Server static files (`map.html`, `map.js`) | One new line `#tracking` in the status block. `map.css` not affected (the block already wraps). |
| Locator domain (`tracking`, `location`) | New `TrackingState` value and pure rule `trackingStateOf()`. `Tracker` records `stillSince` with a clock and calls back when it changes. `Sample` gains `tracking`; one shared sample builder. |
| Locator foreground core (`foreground`) | `LocationServiceCore` computes the state, produces a sample at start and on change, checks the permission every 30 s, and hands the state to the one-shot. |
| Locator queue (`queue`) | `QueuedSample` gains the optional `tracking` (wire and stored form). Send and retry rules unchanged. |
| Locator Android adapters, manifest, UI | Not affected: `LocationService` keeps its wiring (`onReport` already enqueues); the status screen shows no state (functional Exclusiones). |
| Agent (`agent/`) | Not affected. |
| CI | Not affected: the workflows already run the server tests (browser included) and the locator Gradle tasks. |

## Technical requirements

| ID | FR | Requirement |
| --- | --- | --- |
| TS-TRKSTATUS-001 | FR-TRKSTATUS-001 | A sample without the key `tracking` parses as before with `tracking: None`, is stored with both columns `NULL`, and the response body is the unchanged `Ack`. |
| TS-TRKSTATUS-002 | FR-TRKSTATUS-002, -003 | `read_sample` reads `tracking` last, after `network`, with `read_tracking` (see "Server components"): `Fields::object`, then `state`, then `since`. The first broken rule names its path (`samples[i].tracking…`) and the batch is rejected before the transaction, so nothing is stored and the last contact does not move. Unknown keys inside `tracking` are never read. |
| TS-TRKSTATUS-003 | FR-TRKSTATUS-002, -004 | The sample insert binds `tracking_state` (`moving`, `still`, `reduced`, `no_permission` or `NULL`) and `tracking_since` (`still` only, else `NULL`). `ON CONFLICT (device_id, client_id) DO NOTHING` is unchanged, so a resent id keeps its first state, also when the resend has another one or none. |
| TS-TRKSTATUS-004 | FR-TRKSTATUS-002 | Migration `20261203120000_samples_tracking.sql` adds the two columns with CHECKs that mirror the input rules (see "Migration"). |
| TS-TRKSTATUS-005 | FR-TRKSTATUS-005, -006 | The status query selects `s.tracking_state, s.tracking_since` of the same latest row (highest `ts`, then highest rowid). `sample.tracking` is `{"state": …}` plus `"since"` only when it is set; the key `tracking` is omitted (`skip_serializing_if`) when `tracking_state` is `NULL`. No other row is read for it. |
| TS-TRKSTATUS-006 | FR-TRKSTATUS-005 | Everything else in `GET /status/{device}` is unchanged: keys, `404`, `503`, `cache-control: no-store`, panel listener only. |
| TS-TRKSTATUS-007 | FR-TRKSTATUS-007 | `map.js` renders `#tracking` with `textContent` = `"Rastreo: " + text`: `moving` → `en movimiento`; `still` → `parado desde ` + `formatClock(since)`; `reduced` → `reducido (batería baja)`; `no_permission` → `sin permiso de ubicación`. `formatClock(ms)` = `pad(getHours()) + ":" + pad(getMinutes())` of `new Date(ms)` (browser local time, 00–23). |
| TS-TRKSTATUS-008 | FR-TRKSTATUS-008 | `#tracking` is visible only in block state `ok` and only when `trackingLine(sample.tracking)` returns a line. Otherwise it is `hidden` and its `textContent` is `""`, so no text containing «Rastreo» exists in the page, visible or not. A missing, non-object or unknown `tracking`, or `still` without a finite `since`, gives no line; `isStatus` does not change, so such a value never turns the block into `error`. |
| TS-TRKSTATUS-009 | FR-TRKSTATUS-009 | The line is rendered in `renderDeviceStatus()` from the single status fetch at page start; `load()` (day change) never touches it; no new fetch or timer. |
| TS-TRKSTATUS-010 | FR-TRKSTATUS-010 | Pure rule `trackingStateOf(location: Boolean, reduced: Boolean, stillSince: Long?): TrackingState`: `!location` → `no_permission`; else `reduced` → `reduced`; else `stillSince != null` → `still(stillSince)`; else `moving`. `location` is fine or coarse location granted (the core's `hasLocation`). |
| TS-TRKSTATUS-011 | FR-TRKSTATUS-011 | `Tracker.stillSince: Long?` (read-only outside). `startStopping()` sets it to `clock.nowMs()` when it is `null` (the instant the stop-point request opens, by `STILL` or by the no-movement timer). `resume()` and `stop()` set it to `null`. So it is stable from `STOPPING` through `STILL`, and a new stop after moving gets a new time. Each change of `stillSince` calls `onStillChange()`. |
| TS-TRKSTATUS-012 | FR-TRKSTATUS-012 | `LocationServiceCore.reportIfChanged()`: does nothing in `STOPPED`; otherwise, when `trackingState() != lastSent`, produces a sample. It runs on `onStillChange` (tracker), after a mode change in `onBattery`, and on the permission check. A change that leaves `trackingState()` equal (still while reduced, a battery report inside the mode) produces nothing. |
| TS-TRKSTATUS-013 | FR-TRKSTATUS-012 | Permission check: while the core is not `STOPPED`, a coroutine in the core scope runs `reportIfChanged()` every `TRACKING_CHECK_MS = 30_000`. Started (idempotently) when the service starts running, cancelled in `stop()`. Android has no callback for an app's own permission change, so a revoke or grant is seen within 30 s, inside the 1 min bound. |
| TS-TRKSTATUS-014 | FR-TRKSTATUS-013 | In `onBootOrRestart()`, branch `canRunIdle`, after `tracker.start()`: one sample with the initial state (`moving`, or `reduced` per `watchBattery()`). A start of an already running service produces nothing. In `onFixStart()` the one-shot report is the start sample: the core sets `lastSent = trackingState()` before `oneShot.request()`, so no extra sample is produced and TC-266 sees exactly one sample for the shell start. |
| TS-TRKSTATUS-015 | FR-TRKSTATUS-010, -011 | `OneShot` takes `tracking: () -> TrackingState? = { null }` and puts its value in the report sample at the moment it builds the sample. The core passes `{ stateForSample() }`, which returns `trackingState()` and records it in `lastSent`. |
| TS-TRKSTATUS-016 | FR-TRKSTATUS-014 | A state sample is `onReport(Report(fix = null, sample))`, the same path as a one-shot report without fix: `QueueSender.enqueue(report)` → `OfflineQueue.add(report)` stores it with a new UUID client id and triggers a send at once with network. Persistence, discard, removal after confirmation and resend without duplicates are the queue's existing rules. |
| TS-TRKSTATUS-017 | FR-TRKSTATUS-015 | Wire form: `QueuedSample.tracking: WireTracking? = null`, `WireTracking(state: String, since: Long? = null)`. With `WireJson` (`explicitNulls = false`) a `null` `tracking` or `since` is omitted. Only `trackingStateOf()` builds a `TrackingState`, so `since` exists only with `still` and comes from the clock (> 0). |
| TS-TRKSTATUS-018 | FR-TRKSTATUS-016 | Nothing new is logged: `Tracker`, `LocationServiceCore`, `OneShot` and the queue add no log call. |
| TS-TRKSTATUS-019 | FR-TRKSTATUS-017 – -019 | Tests per "Test files"; locator tests through `TrackingHarness` with virtual time only; example values of `testcases.md`. |
| TS-TRKSTATUS-020 | FR-TRKSTATUS-020 | `server/README.md`: the `tracking` row in the telemetry field table, a sample example with `tracking`, the `400` paths, the `sample.tracking` key in "Device status", the line in "Map page", the two columns in "Schema". |
| TS-TRKSTATUS-021 | FR-TRKSTATUS-021 | `apps/locator/README.md`: a "Tracking state" paragraph in "Continuous tracking" (values, priority, sample at start and on change, 30 s permission check), and the four checklist items in "Manual checklist on the device". |

## Server components

### `server/migrations/20261203120000_samples_tracking.sql` (new)

Later than the newest migration on `main` (`20261129200000_samples_by_device_ts.sql`).

```sql
-- Tracking state reported with a sample (issue #86). NULL on samples without it (older locators).
ALTER TABLE samples ADD COLUMN tracking_state TEXT
    CHECK (tracking_state IN ('moving', 'still', 'reduced', 'no_permission'));
ALTER TABLE samples ADD COLUMN tracking_since INTEGER   -- Unix ms, device clock; only with 'still'
    CHECK (tracking_since > 0)
    CHECK (CASE WHEN tracking_state = 'still' THEN tracking_since IS NOT NULL ELSE tracking_since IS NULL END);
```

SQLite allows `CHECK` in `ADD COLUMN` (tested against existing rows, all `NULL`, which pass) and a column CHECK may
name another column. `STRICT` is kept: both columns have a declared type.

### `server/src/telemetry/batch.rs`

```rust
/// One battery and network reading.
pub struct Sample {
    // … unchanged fields …
    /// The tracking state the device reported; `None` from older locators.
    pub tracking: Option<Tracking>,
}

/// The tracking state of a sample; `since` exists only with `Still`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tracking {
    Moving,
    Still { since: i64 },
    Reduced,
    NoPermission,
}

impl Tracking {
    pub fn state(self) -> &'static str { /* "moving" | "still" | "reduced" | "no_permission" */ }
    pub fn since(self) -> Option<i64> { /* Some only for Still */ }
}
```

`read_sample` ends with `tracking: read_tracking(fields)?`:

```rust
fn read_tracking(sample: &Fields<'_>) -> Result<Option<Tracking>, Invalid> {
    if !sample.fields.contains_key("tracking") {
        return Ok(None);
    }
    let tracking = sample.object("tracking")?;                 // "samples[i].tracking must be an object"
    let state = tracking.get("state", STATE_RULE, |v| match v.as_str()? {
        s @ ("moving" | "still" | "reduced" | "no_permission") => Some(s),
        _ => None,
    })?;
    let has_since = tracking.fields.contains_key("since");
    Ok(Some(match state {
        "still" => Tracking::Still { since: tracking.get("since", TS_RULE, timestamp)? },
        _ if has_since => return Err(tracking.problem("since", "must be absent unless tracking.state is still")),
        "moving" => Tracking::Moving,
        "reduced" => Tracking::Reduced,
        _ => Tracking::NoPermission,
    }))
}

const STATE_RULE: &str = "must be one of moving, still, reduced, no_permission";
```

Messages (each prefixed `invalid batch: ` by the handler, `400`):

| Input | Message |
| --- | --- |
| `tracking` not an object (`"moving"`, `[]`, `null`) | `samples[i].tracking must be an object` |
| no `state` (`{}`) | `samples[i].tracking.state is missing` |
| `state` not one of the four, case-sensitive, or not a string | `samples[i].tracking.state must be one of moving, still, reduced, no_permission` |
| `still` without `since` | `samples[i].tracking.since is missing` |
| `since` not an integer > 0 (`0`, `-5`, `1.5`, string) | `samples[i].tracking.since must be an integer greater than 0` |
| `since` with `moving`, `reduced`, `no_permission` | `samples[i].tracking.since must be absent unless tracking.state is still` |

The unit test `a_valid_batch_is_typed_and_unknown_fields_are_ignored` builds a `Sample` literal; it gains
`tracking: None`.

### `server/src/telemetry.rs`

The sample `INSERT` adds `tracking_state, tracking_since` with
`.bind(sample.tracking.map(Tracking::state))` and `.bind(sample.tracking.and_then(Tracking::since))`. Nothing else
changes.

### `server/src/status.rs`

- `STATUS_QUERY` adds `s.tracking_state, s.tracking_since` to the select list; the join is unchanged.
- `Row` gains `Option<String>, Option<i64>`.
- Response types:

  ```rust
  #[derive(Serialize)]
  struct Sample {
      ts: i64,
      battery: Battery,
      network: Network,
      #[serde(skip_serializing_if = "Option::is_none")]
      tracking: Option<Tracking>,
  }

  #[derive(Serialize)]
  struct Tracking {
      state: String,
      #[serde(skip_serializing_if = "Option::is_none")]
      since: Option<i64>,
  }
  ```

- `status_of`: `tracking = state.map(|state| Tracking { state, since })`. The database CHECKs guarantee the pair is
  consistent; the handler does not re-validate.

### `server/static/map.html`

After `#network`, before `#last-seen`: `<p id="tracking" hidden></p>`. No static label inside it: the whole line is
set by the script, so a hidden line holds no «Rastreo» text.

### `server/static/map.js`

```js
const TRACKING_TEXT = {
  moving: 'en movimiento',
  reduced: 'reducido (batería baja)',
  no_permission: 'sin permiso de ubicación',
};

/** Local `HH:MM` of a Unix ms time. */
function formatClock(ms) {
  const time = new Date(ms);
  return pad(time.getHours()) + ':' + pad(time.getMinutes());
}

/** The «Rastreo: …» line of a sample's tracking state, or null when there is none to show. */
function trackingLine(tracking) {
  if (!tracking || typeof tracking !== 'object') return null;
  if (tracking.state === 'still') {
    return Number.isFinite(tracking.since) ? 'Rastreo: parado desde ' + formatClock(tracking.since) : null;
  }
  return Object.hasOwn(TRACKING_TEXT, tracking.state) ? 'Rastreo: ' + TRACKING_TEXT[tracking.state] : null;
}
```

`renderDeviceStatus()` adds:

```js
const line = state === 'ok' ? trackingLine(body.sample.tracking) : null;
const trackingEl = byId('tracking');
trackingEl.textContent = line ?? '';
trackingEl.hidden = line === null;
```

`pad` is the existing helper at the top of the file. Page contract of `../device-status/technical.md` gains:

| `data-state` | `#tracking` |
| --- | --- |
| `ok`, sample with a valid `tracking` | visible, `Rastreo: …` |
| `ok` without `tracking`, `loading`, `no-samples`, `never`, `error` | hidden, empty |
| `unknown-device` | whole block hidden |

## Locator components

All under `apps/locator/app/src/main/java/com/jorge/locator/`.

### `location/Report.kt`

```kotlin
data class Sample(val ts: Long, val battery: Battery, val network: Network, val tracking: TrackingState? = null)

/** The tracking state put in a sample; build it with `trackingStateOf`. [since] only with [STILL]. */
data class TrackingState(val state: String, val since: Long? = null) {
    companion object {
        const val MOVING = "moving"
        const val STILL = "still"
        const val REDUCED = "reduced"
        const val NO_PERMISSION = "no_permission"
    }
}

/** A sample of the battery and network now, clamped as the batch rules ask, with [tracking]. */
fun DeviceState.sampleAt(ts: Long, tracking: TrackingState?): Sample
```

`sampleAt` is `OneShot.sampleNow()` moved out unchanged (level clamped to 0–100, signal dropped with `none` or outside
[-150, 0]), plus `tracking`. `OneShot` calls `device.sampleAt(clock.nowMs(), tracking())`.

### `tracking/TrackingStatus.kt` (new)

```kotlin
/** The state a sample reports, by priority: no location permission, reduced tracking, still, moving. */
fun trackingStateOf(location: Boolean, reduced: Boolean, stillSince: Long?): TrackingState = when {
    !location -> TrackingState(TrackingState.NO_PERMISSION)
    reduced -> TrackingState(TrackingState.REDUCED)
    stillSince != null -> TrackingState(TrackingState.STILL, stillSince)
    else -> TrackingState(TrackingState.MOVING)
}
```

### `tracking/Tracker.kt`

- Constructor: new `clock: Clock` after `scope`, and `onStillChange: () -> Unit = {}` after `onPoint`.
- New `var stillSince: Long? = null; private set`.
- `startStopping()`: `if (stillSince == null) { stillSince = clock.nowMs(); onStillChange() }` after the stop request
  opens and `state = STOPPING`.
- `resume()`: after `state = MOVING`, `if (stillSince != null) { stillSince = null; onStillChange() }`.
- `stop()`: `stillSince = null`, no callback (the core is stopping).
- The class doc comment names `stillSince`.

The callback runs after the tracker state is consistent, so the core may read `stillSince` inside it. It never calls back
into `Tracker`.

### `foreground/LocationServiceCore.kt`

- `device` and `clock` become `private val`. `Tracker(…, scope, clock, onPoint, onStillChange = { reportIfChanged() })`;
  `OneShot(…, onReport, tracking = { stateForSample() })`.
- New state: `lastSent: TrackingState? = null`, `checking: Job? = null`. New constant `TRACKING_CHECK_MS = 30_000L`.

```kotlin
private fun trackingState(): TrackingState = trackingStateOf(hasLocation(permissions), reduced, tracker.stillSince)

/** The state a sample produced now carries; it becomes the last one reported. */
private fun stateForSample(): TrackingState = trackingState().also { lastSent = it }

private fun reportState() {
    onReport(Report(null, device.sampleAt(clock.nowMs(), stateForSample())))
}

private fun reportIfChanged() {
    if (state == State.STOPPED || trackingState() == lastSent) return
    reportState()
}

/** Android has no callback for the app's own permissions: look every 30 s while running. */
private fun checkPeriodically() {
    if (checking != null) return
    checking = scope.launch {
        while (true) {
            delay(TRACKING_CHECK_MS)
            reportIfChanged()
        }
    }
}
```

| Place | Change |
| --- | --- |
| `onBootOrRestart()`, `canRunIdle` branch | after `tracker.start()`: `reportState()`, `checkPeriodically()` |
| `onFixStart()` | after `tracker.start()` (when it runs) and before `oneShot.request()`: `lastSent = trackingState()`, `checkPeriodically()` |
| `onBattery()` | after `tracker.setReduced(next)`: `reportIfChanged()` |
| `stop()` | `checking?.cancel()`, `checking = null`, `lastSent = null` |

`onReport` is now also called by the core, so its default stays `{}` and `LocationService` is unchanged.

### `queue/Wire.kt`, `queue/OfflineQueue.kt`

```kotlin
@Serializable
data class QueuedSample(
    val id: String, val ts: Long, val battery: WireBattery, val network: WireNetwork,
    val tracking: WireTracking? = null,
)

@Serializable
data class WireTracking(val state: String, val since: Long? = null)
```

`OfflineQueue.add(report)` maps `s.tracking?.let { WireTracking(it.state, it.since) }`. Queue files written before
this change decode with `tracking = null`; files written after it decode on an older build (`ignoreUnknownKeys`).

## Data flow

1. Locator: an event (start, `STILL` or no-movement timeout, resume, battery mode change, 30 s permission check, one-shot
   report) → `trackingState()` → sample with battery, network and `tracking` → offline queue → `POST /telemetry/{device}`.
2. Server: identity → `batch::parse` (tracking rules) → `BEGIN IMMEDIATE` → insert (first values kept) → last contact
   → commit → `200` with the ids.
3. Panel: `GET /status/{device}` → latest sample with `tracking` → `map.js` renders «Rastreo: …» once at page load.

## Validation and errors

| Situation | Behaviour |
| --- | --- |
| Sample without `tracking` | Accepted; stored `NULL`; no `tracking` in the status; no line. |
| `tracking` breaking a rule | `400 invalid batch: samples[i].tracking…`; nothing stored; same body → same message. |
| Resend with another or no `tracking` | `200`; first state kept. |
| Latest sample without `tracking`, older one with it | No `tracking`, no line (only the latest row is read). |
| Unknown `state` in a status body (not produced by this server) | No line; the rest of the block renders. |
| Locator: permission revoked while running | `no_permission` sample within 30 s (in practice Android kills the process; on restart without permission the service stops and sends nothing, FR-FGSERVICE-018). |
| Locator: offline | State samples queue and go when the network returns, each with its own id. |
| Locator: queue write fails | The sample is lost like any report (existing rule); `lastSent` already moved, so it is not retried until the next change. Accepted. |

## Concurrency

- Server: unchanged. The insert stays in the `BEGIN IMMEDIATE` transaction; the status stays one `SELECT`.
- Locator: single-threaded on the main dispatcher as before. Tracker callbacks, battery receiver, the 30 s check and the
  one-shot report all run there, so `lastSent` needs no lock. `OfflineQueue.add` is `@Synchronized` and already called
  from these paths (`onPoint`). The 30 s check is a coroutine `delay`; it does not wake the device (no alarm, no wake
  lock), and the tests drive it with virtual time.

## Compatibility

- Old locator → new server: accepted (field optional). New locator → old server: the old parser ignores unknown keys,
  so `tracking` is dropped silently. Either deploy order works; deploy the server first so states are kept from the
  first sample.
- `GET /status/{device}` only adds an optional key; the panel's `isStatus` accepts it.
- `Sample(ts, battery, network)`, `OneShot(…)` and `QueuedSample(…)` keep compiling through defaults, so `OneShotHarness`,
  `QueueHarness` and their cases are unaffected.
- minSdk 31: no new API.

## Migration

- Forward: the two `ALTER TABLE samples ADD COLUMN` of `20261203120000_samples_tracking.sql`, applied by
  `open_database` on start and by every CLI subcommand. Existing rows get `NULL` in both; no rewrite of the table.
- Rollback: stop the server; `ALTER TABLE samples DROP COLUMN tracking_since;` then
  `ALTER TABLE samples DROP COLUMN tracking_state;` (in this order: the CHECK of `tracking_since` names
  `tracking_state`); `DELETE FROM _sqlx_migrations WHERE version = 20261203120000;`; start the older binary.
- Data at risk: on rollback, the tracking states stored since the deploy are lost. No other data changes. Forward, no
  data changes.

## Amended technical requirements

- **TS-TELEMETRY-BATCH** (`../telemetry-batch/technical.md`): the sample has the optional `tracking`
  (TS-TRKSTATUS-001 – -004).
- **TS-STATUS-004** (`../device-status/technical.md`): `sample` also has `tracking` when stored (TS-TRKSTATUS-005);
  the page contract gains `#tracking` (TS-TRKSTATUS-007, -008).
- **`../locator-tracking/technical.md`**: `Tracker` takes a `Clock` and an `onStillChange` callback and exposes
  `stillSince` (TS-TRKSTATUS-011). The exclusion "battery and network samples in tracking" no longer holds for state
  changes (FR-TRKSTATUS-012); a tracking point is still a fix without sample.
- **`../locator-low-battery/technical.md`** TS-LOWBATT-003: `onBattery` also calls `reportIfChanged()` on a mode change.

## Files to change

| File | Change |
| --- | --- |
| `server/migrations/20261203120000_samples_tracking.sql` (new) | The two columns. |
| `server/src/telemetry/batch.rs` | `Tracking`, `Sample.tracking`, `read_tracking`, `STATE_RULE`; unit test literal. |
| `server/src/telemetry.rs` | Insert binds the two columns. |
| `server/src/status.rs` | Query, `Row`, `Tracking`, `Sample.tracking`. |
| `server/static/map.html` | `#tracking`. |
| `server/static/map.js` | `TRACKING_TEXT`, `formatClock`, `trackingLine`, rendering. |
| `server/README.md` | Per TS-TRKSTATUS-020. |
| `apps/locator/app/src/main/java/com/jorge/locator/location/Report.kt` | `Sample.tracking`, `TrackingState`, `sampleAt`. |
| `apps/locator/app/src/main/java/com/jorge/locator/location/OneShot.kt` | `tracking` parameter; uses `sampleAt`. |
| `apps/locator/app/src/main/java/com/jorge/locator/tracking/TrackingStatus.kt` (new) | `trackingStateOf`. |
| `apps/locator/app/src/main/java/com/jorge/locator/tracking/Tracker.kt` | `clock`, `stillSince`, `onStillChange`. |
| `apps/locator/app/src/main/java/com/jorge/locator/foreground/LocationServiceCore.kt` | State, start sample, change samples, 30 s check. |
| `apps/locator/app/src/main/java/com/jorge/locator/queue/Wire.kt` | `WireTracking`, `QueuedSample.tracking`. |
| `apps/locator/app/src/main/java/com/jorge/locator/queue/OfflineQueue.kt` | Maps `tracking`. |
| `apps/locator/README.md` | Per TS-TRKSTATUS-021. |
| `docs/specifications/{telemetry-batch,device-status,locator-tracking,locator-low-battery}/technical.md` | Header note pointing here (done by this stage). |

`LocationService.kt`, `AndroidManifest.xml`, `map.css`, `panel_assets.rs`, `lib.rs`, `device_list.rs`,
`retention.rs` and the Gradle files do not change.

## Test files

| File | Test cases | Level |
| --- | --- | --- |
| `server/tests/tracking_status.rs` (new) | TC-251 – TC-259, TC-275 | integration: `Db::migrated()`, its `device_router()` and `panel_router()` on one pool, devices enrolled with `Cli`, the existing `common` helpers `post`, `reply`, `get`, `batch`, `sample`, `set` |
| `server/tests/tracking_status_browser.rs` (new) | TC-260 – TC-265 | e2e (browser): `ServerProcess`, `Cli`, `tests/browser/mod.rs`, as `status_browser.rs` |
| `server/tests/browser/mod.rs` | — | `STATUS_SNAPSHOT` and `StatusView` gain `tracking` (visible text of `#tracking`) and its box; nothing else changes |
| `server/tests/tracking_status_readme.rs` (new) | TC-279 | integration: reads `server/README.md`, as `status_readme.rs` |
| `apps/locator/app/src/test/java/com/jorge/locator/tracking/TrackingStatusStartTest.kt` (new) | TC-266, TC-272 | integration (JVM) through `TrackingHarness` |
| `…/tracking/TrackingStatusChangeTest.kt` (new) | TC-267 – TC-271 | same |
| `…/tracking/TrackingStatusQueueTest.kt` (new) | TC-273 | same |
| `…/tracking/TrackingStatusContractTest.kt` (new) | TC-274 | same: replays the scenarios of TC-266 – TC-273 (shared builders) and checks every received sample |
| `…/tracking/LogPrivacyTest.kt` | TC-276 (added); earlier cases stay | integration (JVM), `System.out`/`System.err` captured |
| `…/tracking/TrackingHarness.kt` | — | exposes `deviceState: FakeDeviceState` (passed to the core, so a case sets `B(10, unplugged)` for the sample); `serverSamples()` (every sample received, in order); `trackingOf(sample)`; `fixRequests` (requests carrying at least one fix); `revokeLocation()` / `grantLocation()` that edit `permissions.granted` |
| `…/Fakes.kt` | — | manual-case note for #86: TC-280 the manual checklist and README check; TC-277, TC-278 review |
| — | TC-277, TC-278, TC-280 | review of test sources and READMEs |

Notes for the tests stage:

- Existing locator cases that count batches or samples now also see the start sample (and state samples). Amend only
  their counting, keeping what they prove, by counting `fixRequests` or fix ids instead of all requests: at least
  `MovingTest` TC-133 (single request with no sample) and TC-138, `OfflineTrackingTest` (requests and queue count
  before the network returns), `LowBatteryNotificationTest` (requests with samples and no fixes) and any other case the
  run shows. `foreground/` cases use `ServiceHarness`, whose core has no `onReport`, and are unaffected; queue and
  one-shot harnesses are unaffected.
- TC-268: the stop instant is the `Opened` event of the stop request in `FakeTrackingLocation.events`; the harness
  records the virtual time of each event, or the case reads `nowMs` right after the no-movement timeout.
- TC-271: the 30 s check sees the revoke at T0+150000 and the grant at T0+600000, inside the 1 min bound.
- TC-256: one post per row; compare the full `400` body of the first and the repeated post.
- TC-261: `SINCE_SUMMER` checks the CEST offset through the browser's `Europe/Madrid` zone; no clock override is needed
  because `since` is a fixed instant.
- TC-265: day change through the existing day control; the `/status/` request count from the browser driver.

## Refactoring

`OneShot.sampleNow()` moves to `DeviceState.sampleAt()` so the core builds state samples with the same clamping.
Reason: one sample shape for both producers (FR-TRKSTATUS-015). Scope: one private function made shared; the one-shot
cases cover it. Risk low.

## Manual follow-ups

1. Run the four checklist items of FR-TRKSTATUS-021 (TC-280) on the reference device before deployment.
2. Human review of the schema migration before merge.

---

# Amendment of issue #146: the `anti_theft` tracking state

Functional requirements: FR-TRKSTATUS-022 to FR-TRKSTATUS-026 (`functional.md`, "Estado antirrobo (#146)"). Origin:
issue #146 (part of #122), owner's answer 4 of 2026-12-28. Test cases: `docs/changes/2026-12-26-2323-issue-146-122-rastrear-con-alta-frecuencia-mientr/testcases.md`
(TC-016 to TC-023 for the server and the panel; TC-060 to TC-064 for the locator, specified in
`../locator-anti-theft-tracking/technical.md` as TS-ATTRACK-013). Wire contract with the locator:
`../locator-anti-theft-tracking/contract.md` (section 4). Decisions: ADR 0003, ADR 0006. Prerequisites: #86 and #145 are
on `main`. No new dependency.

**Hard to undo**: this part adds a schema migration that rebuilds the `samples` table (see "Migration (amendment)"), so
the merge is left to a human.

## Tiers (amendment)

| Tier | Change |
| --- | --- |
| Server batch parsing (`telemetry/batch.rs`) | `Tracking` gains `AntiTheft`; the accepted `state` values become five; `since` stays only for `still`. |
| Server device API (`telemetry.rs`) | Not affected: it binds `Tracking::state()` and `Tracking::since()`. |
| Server persistence | One migration widens the `CHECK` of `samples.tracking_state` (table rebuild). |
| Server panel API (`status.rs`) | Not affected: it returns the stored string (`anti_theft`) with no `since`. |
| Server static files (`map.js`) | `TRACKING_TEXT` gains `anti_theft: 'antirrobo'`. |
| Locator | Its own change: `../locator-anti-theft-tracking/technical.md` (TS-ATTRACK-013). |
| Agent | Not affected. |

## Technical requirements (amendment)

| ID | FR | Requirement |
| --- | --- | --- |
| TS-TRKSTATUS-022 | 022 | `batch.rs`: `Tracking::AntiTheft` (`state()` → `"anti_theft"`, `since()` → `None` through the existing `_ => None`); `read_tracking` accepts `"anti_theft"` in the `state` match and returns `Tracking::AntiTheft` (the final catch-all arm `_ => Tracking::NoPermission` is replaced by `"no_permission" => Tracking::NoPermission` and `_ => Tracking::AntiTheft`, with the `state` match already limited to the five strings, so no state falls into another). `STATE_RULE` becomes `"must be one of moving, still, reduced, no_permission, anti_theft"`. A `since` with `anti_theft` hits the existing `_ if has_since` arm (`400`); `ANTI_THEFT`, `stealth` and any other string fail `STATE_RULE` (`400`); the batch is rejected before the transaction, so no fix and no sample is stored. |
| TS-TRKSTATUS-023 | 022, 023 | Migration `server/migrations/20261228120000_samples_tracking_anti_theft.sql` (below) replaces the `CHECK` of `tracking_state` with the five values, keeping every other constraint. `ON CONFLICT (device_id, client_id) DO NOTHING` is unchanged, so a resent sample with `anti_theft` stores once (TC-018). |
| TS-TRKSTATUS-024 | 023 | `status.rs` is unchanged: `tracking_state` goes out as `{"state": "anti_theft"}` and `since` is `NULL`, so it is omitted. A later sample without `tracking` still gives no `tracking` key (TS-TRKSTATUS-005). |
| TS-TRKSTATUS-025 | 025 | `server/static/map.js`: `TRACKING_TEXT.anti_theft = 'antirrobo'`, so `trackingLine` gives «Rastreo: antirrobo». Nothing else changes: no new fetch or timer (FR-TRKSTATUS-009). |
| TS-TRKSTATUS-026 | 024 | The locator's priority rule is TS-ATTRACK-013; the server stores the state it receives and does not decide the priority. |
| TS-TRKSTATUS-027 | 026 | `server/README.md`: the `tracking` row of the field table lists the five values (`anti_theft` without `since`), the sample example or `400` list mentions it, "Device status" lists it, and "Map page" has the «Rastreo: antirrobo» line (FR-TRKSTATUS-020). |

## Migration (amendment)

SQLite cannot change a column `CHECK`, and `DROP COLUMN` fails on a column that appears in a `CHECK`, so the table is
rebuilt. `samples` is not referenced by any foreign key (it is a child of `devices` only), so no `PRAGMA
foreign_keys` change is needed inside sqlx's migration transaction. New file, later than the newest on `main`
(`20261225230000_bursts.sql`):

```sql
-- Tracking state `anti_theft` on samples (issue #146): widens the CHECK of tracking_state by rebuilding the table.
CREATE TABLE samples_new (
    id               INTEGER PRIMARY KEY,
    device_id        TEXT NOT NULL REFERENCES devices (id),
    client_id        TEXT NOT NULL,
    ts               INTEGER NOT NULL,     -- Unix ms, device clock
    battery_level    INTEGER NOT NULL CHECK (battery_level BETWEEN 0 AND 100),
    battery_charging INTEGER NOT NULL CHECK (battery_charging IN (0, 1)),
    network_type     TEXT NOT NULL CHECK (network_type IN ('wifi', 'mobile', 'none')),
    network_signal   INTEGER CHECK (network_signal BETWEEN -150 AND 0),  -- dBm; NULL when absent
    received_at      INTEGER NOT NULL,     -- Unix ms, server clock
    tracking_state   TEXT
        CHECK (tracking_state IN ('moving', 'still', 'reduced', 'no_permission', 'anti_theft')),
    tracking_since   INTEGER               -- Unix ms, device clock; only with 'still'
        CHECK (tracking_since > 0)
        CHECK (CASE WHEN tracking_state = 'still' THEN tracking_since IS NOT NULL ELSE tracking_since IS NULL END),
    UNIQUE (device_id, client_id),
    CHECK (network_type <> 'none' OR network_signal IS NULL)
) STRICT;

INSERT INTO samples_new (id, device_id, client_id, ts, battery_level, battery_charging, network_type,
                         network_signal, received_at, tracking_state, tracking_since)
SELECT id, device_id, client_id, ts, battery_level, battery_charging, network_type,
       network_signal, received_at, tracking_state, tracking_since
FROM samples;

DROP TABLE samples;
ALTER TABLE samples_new RENAME TO samples;
CREATE INDEX samples_by_device_ts ON samples (device_id, ts);
```

Row ids are copied, so `ORDER BY ts DESC, id DESC` (the latest-sample rule) is unchanged. Existing rows satisfy the new
`CHECK` because it is a superset. The unique index on `(device_id, client_id)` is recreated by `UNIQUE`; the only other
index is `samples_by_device_ts`. `retention::purge`, `device_deletion::CHILD_DELETES`, `telemetry.rs` and `status.rs`
use the table by name and need no change.

- Data at risk: every row of `samples` is copied once; a failure rolls the whole migration back (sqlx runs it in one
  transaction), leaving the old table. Take a copy of the SQLite file before deploying.
- Rollback: redeploy the previous binary; it ignores the wider `CHECK`. If rows with `anti_theft` exist and the old
  `CHECK` must come back, first `UPDATE samples SET tracking_state = 'moving' WHERE tracking_state = 'anti_theft';`
  and rebuild the table with the four values (the `CREATE`/`INSERT`/`DROP`/`RENAME` above with the old list). The
  rebuild loses nothing else.
- The file is outside `src/**` and `tests/**`; see "Manual follow-ups (amendment)".

## Files to change (amendment)

| File | Change |
| --- | --- |
| `server/migrations/20261228120000_samples_tracking_anti_theft.sql` | New (above). |
| `server/src/telemetry/batch.rs` | `Tracking::AntiTheft`, `read_tracking`, `STATE_RULE`. |
| `server/static/map.js` | `TRACKING_TEXT.anti_theft`. |
| `server/README.md` | TS-TRKSTATUS-027. |
| `server/tests/tracking_status_anti_theft.rs` (new) | TC-016, TC-017, TC-018, TC-019 (routers in process, temporary SQLite; TC-017 posts three bad batches and counts rows in `fixes` and `samples`; TC-019 posts `moving`, `anti_theft`, then a sample without `tracking`, and reads `GET /status/{device}`). |
| `server/tests/anti_theft_notice_readme.rs` | TC-020 (with TC-015, see `../anti-theft-mode/technical.md`). |
| `server/tests/tracking_status_anti_theft_browser.rs` (new) | TC-021, TC-022 (headless Chrome, as `tracking_status_browser.rs`, `live_map_browser.rs`). |
| `server/tests/anti_theft_notice_feature_path.rs` (new) | TC-023 (also in `../anti-theft-mode/technical.md`). |

Test mapping by TS: TS-TRKSTATUS-022 TC-016, TC-017; TS-TRKSTATUS-023 TC-016, TC-018; TS-TRKSTATUS-024 TC-019;
TS-TRKSTATUS-025 TC-021; TS-TRKSTATUS-026 TC-060 to TC-064 (locator); TS-TRKSTATUS-027 TC-020.

Notes:

- TC-021, second half. The test case says the line changes "after the periodic query", but FR-TRKSTATUS-009 and the
  code load the status block once at page start (`map.js` calls `loadStatus()` once; the 30 s poll fetches only fixes),
  and the functional specification is the authority. The test therefore opens a new page load after the `moving` sample
  and checks «Rastreo: en movimiento» and no «antirrobo». A periodic status refresh is not added (it would change
  FR-TRKSTATUS-009).
- TC-022: "a new fix with the map open appears after the periodic query" is the existing fixes poll (FR-LIVEMAP); the
  four coincident points are four rows of `fixes` with distinct `ts`, so the track keeps four points (no de-duplication
  by position exists in `map.js`; the test asserts the count of drawn points).
- TC-023: `GET /locations/{device}?from&to` already orders by `ts`; the case guards that a repeated position loses no
  row.

## Manual follow-ups (amendment)

1. The migration, `server/static/map.js` and `server/README.md` are outside `src/**` and `tests/**` of `server/`: a
   human must allow those paths or apply those files; TC-016 to TC-019 (CHECK), TC-021 and TC-020 fail until then.
2. Human review of the schema migration before merge, and a backup copy of the database before deployment.
3. Existing tests that assert the four-value list (`tracking_status.rs`, `tracking_status_readme.rs`, the `400` text with
   `STATE_RULE`) are updated by the tests stage.
