# Technical specification: locator clock kiosk

Functional specification: `functional.md` (this folder). Origin: issue #128 (parent #118), on top of #127
(`../lock-schedules/`, merged on `main`; its server contract is unchanged). Test cases:
`docs/changes/2026-12-23-0720-issue-128-118-entrar-y-salir-del-kiosko-de-reloj/testcases.md` (TC-001 to TC-044).
Decision: ADR 0007 (device time zone). Single component to change: `locator`. The server side already exists and is not
touched; the locator depends only on the shapes fixed in `contract.md` (this folder).

Sensitive change (privileged display over other apps, new permissions, device lock behaviour): human review and merge
(AGENTS.md rule 6).

## Prerequisites

None missing. #127 is merged (`GET /lock-schedules/{device}`, `LOCK`/`UNLOCK`/`RELOAD_LOCK_SCHEDULES`, `reason`), as are
the command connection (#32) and the device id (`DeviceIdStore`). No new dependency: `java.time` (minSdk 31),
`kotlinx.serialization`, OkHttp, coroutines and MockWebServer are already there; `build.gradle.kts` and
`libs.versions.toml` do not change.

## Tiers

| Tier | Change |
| --- | --- |
| Locator domain (new `kiosk` package, plain Kotlin) | `LockSchedule` parsing and evaluation, `KioskController` (state, order in force, alarm), `Kiosk` (commands and fetching), `KioskTexts`/`KioskRefresher` (what the kiosk shows). JVM-tested with fakes. |
| Locator Android adapters | `ClockLockActivity`, `AndroidKioskSurface`, `AndroidChangeAlarm`, `KioskReceiver`; wiring in `LocatorApplication` and `LocationService`. Not JVM-tested; manual checklist. |
| Locator command connection | `WireCommand.reason`; `CommandChannel` runs `LOCK`, `UNLOCK`, `RELOAD_LOCK_SCHEDULES` through a new `KioskCommandHandler`. Acks, dedupe (`DoneCommands`) and HTTP fallback unchanged. |
| Locator network | New `GET {api}/lock-schedules/{device id}` over the existing mutual-TLS client. |
| Locator persistence | Two private files in `filesDir`: `lock-schedules.json`, `lock-order.json`. No migration. |
| Locator manifest | Adds `SCHEDULE_EXACT_ALARM`, `SYSTEM_ALERT_WINDOW`, the activity and the receiver. |
| Server, agent, panel | Not affected: no change to code or contract (functional exclusions). |
| CI | Not affected. Granting the two permissions is deployment work (manual follow-up 2). |

## Wire shapes (from #127, unchanged)

- Command (WebSocket text, `GET /commands/{device}` item): `{"id": 7, "type": "LOCK", "reason": "manual", "status":
  "sent", "created_at": 1767600000000}`; `reason` only on `LOCK`/`UNLOCK`. Unknown fields are ignored. `type`
  `RELOAD_LOCK_SCHEDULES` has no `reason`.
- Ack (unchanged): `{"id": 7, "status": "ok" | "error"}`.
- Schedules: `GET /lock-schedules/device-test-1` → `200 {"schedules": [{"days": ["mon","tue"], "start": "22:00", "end":
  "07:00", "enabled": true}]}`. Days are `mon`..`sun`; `start`/`end` are `HH:MM`, different from each other. A body that
  does not parse to exactly this shape (any schedule invalid, not JSON) counts as a failed fetch, never a partial set.

## Components

All under `apps/locator/app/src/main/java/com/jorge/locator/`.

### `kiosk/Schedules.kt` (pure)

```kotlin
data class LockSchedule(val days: Set<DayOfWeek>, val startMin: Int, val endMin: Int, val enabled: Boolean)

fun parseSchedules(json: String): List<LockSchedule>?          // null = not the wire shape
fun encodeSchedules(set: List<LockSchedule>): String            // the same shape, for the file
fun covered(set: List<LockSchedule>, zone: ZoneId, atMs: Long): Boolean
fun nextChange(set: List<LockSchedule>, zone: ZoneId, afterMs: Long): Long?   // first boundary > after, null if none
fun changedBetween(set: List<LockSchedule>, zone: ZoneId, afterMs: Long, upToMs: Long): Boolean  // boundary in (after, upTo]
```

- Boundaries (as the server's lock schedule module, FR-LOCK-029): for each enabled schedule, each `day` and each local date
  `D` with that weekday, a start `local(D, start)` and an end `local(D + (start > end ? 1 : 0), end)`. `covered` is true
  when `start <= at < end` for any pair over local dates `date(at) - 1` and `date(at)`. `nextChange` scans local dates
  `date(after) - 1 .. date(after) + 8` (one week repeats). `changedBetween` is `nextChange(after) in (after, upTo]`
  (so a long stop is one boolean, not a loop).
- `local(date, minutes)`: `LocalDateTime` → instant with `zone.rules.getValidOffsets`: none (gap) →
  `zone.rules.getTransition(ldt).instant` (the jump, 03:00; not `ZonedDateTime.ofLocal`, which shifts to 03:30); two
  (overlap) → the first element, the earlier instant; one → it (FR-KIOSK-013).
- A disabled schedule produces no boundary. An empty set or `null` is never covered and has no change (FR-KIOSK-009,
  FR-KIOSK-010).
- `parseSchedules` uses `kotlinx.serialization` with `ignoreUnknownKeys`; `HH:MM` is exactly five characters, `00:00` to
  `23:59`; unknown day, empty `days` or `start == end` → `null`.

### `kiosk/Stores.kt`

```kotlin
class ScheduleStore(dir: File) { fun load(): List<LockSchedule>?; fun save(set: List<LockSchedule>) }   // lock-schedules.json
data class Order(val type: OrderType, val atMs: Long)   // enum OrderType { LOCK, UNLOCK }
class OrderStore(dir: File) { fun load(): Order?; fun save(order: Order?) }                             // lock-order.json
```

- Written with the existing `queue.writeAtomically`; read with `try/catch (IOException)`. An absent, unreadable or
  unparsable file is `null` (FR-KIOSK-025, TC-028); the next successful `save` rewrites it. `save` swallows
  `IOException` after the in-memory value is kept (like `DoneCommands`): the kiosk still follows the memory until the
  process dies.
- `lock-order.json`: `{"type":"LOCK","at":1767600000000}`; `save(null)` deletes the file.
- `ScheduleStore.load()` distinguishes "never fetched" from "empty set": both behave as no schedules (FR-KIOSK-009).

### `kiosk/KioskController.kt`

```kotlin
interface KioskSurface {
    val isInFront: Boolean            // the kiosk is the visible, resumed screen
    fun show(): Boolean               // false when Android refuses (no overlay permission)
    fun hide()
}
interface ChangeAlarm {
    fun canScheduleExact(): Boolean
    fun arm(atMs: Long, exact: Boolean)   // replaces any earlier alarm; idle-allowed
    fun cancel()
}
fun interface DeviceZone { fun zone(): ZoneId }   // WallClock-style: tests set it

class KioskController(clock: Clock, zone: DeviceZone, schedules: ScheduleStore, orders: OrderStore,
                      surface: KioskSurface, alarm: ChangeAlarm) {
    fun reevaluate(): Boolean                       // start-up, alarm, time or zone change; true unless show refused
    fun lock(): Boolean                             // order LOCK now, then apply
    fun unlock(): Boolean
    fun replaceSchedules(set: List<LockSchedule>)   // save, end the order, apply
    fun replaceIfDifferent(set: List<LockSchedule>) // FR-KIOSK-024
}
```

All methods are `@Synchronized` (called from the main thread by receivers and from IO threads by commands). State is
loaded from the stores on first use and kept in memory.

`reevaluate` (the single decision point, FR-KIOSK-012, TC-036):

1. `now = clock.nowMs()`, `zone = zone.zone()`.
2. If an order exists and `changedBetween(set, zone, order.atMs, now)`: drop it (memory and file). This one rule gives
   FR-KIOSK-014 (alarm at the change), FR-KIOSK-016 (zone/time change, the change is read in the new zone),
   FR-KIOSK-021 (restart) and "manual rules until the next change" (FR-KIOSK-019). A clock set back before `order.atMs`
   leaves the order.
3. `state = order?.type → LOCKED/NORMAL, else covered(set, zone, now) → LOCKED/NORMAL` (FR-KIOSK-008).
4. Apply: `LOCKED` and `!surface.isInFront` → `ok = surface.show()`; `NORMAL` and `surface.isInFront` → `surface.hide()`.
   Otherwise nothing (no second instance, no-op hide; FR-KIOSK-005, FR-KIOSK-007).
5. Re-arm: `next = nextChange(set, zone, now)`; `null` → `alarm.cancel()`, else `alarm.arm(next, alarm.canScheduleExact())`
   (FR-KIOSK-014, TC-006, TC-007, TC-011). Armed even when refused in step 4, so the next change retries (FR-KIOSK-018).
6. Return `ok`.

`lock()`/`unlock()` save `Order(type, now)` before calling `reevaluate()`, so the order survives a refused show
(FR-KIOSK-018, TC-016) and replaces any earlier one (FR-KIOSK-020, TC-019). `replaceSchedules` saves the set, clears the
order and calls `reevaluate()` (FR-KIOSK-023); `replaceIfDifferent` does so only when `set != current` (list equality,
FR-KIOSK-024). Process start: `reevaluate()` applies the stored set and order (FR-KIOSK-021, FR-KIOSK-022).

### `kiosk/Kiosk.kt` (commands and fetching)

```kotlin
class Kiosk(private val controller: KioskController, private val fetch: suspend () -> List<LockSchedule>?) : KioskCommandHandler {
    suspend fun onServiceStarted()      // controller.reevaluate(); then fetch()?.let { controller.replaceIfDifferent(it) }
    override suspend fun lock(): Boolean = controller.lock()
    override suspend fun unlock(): Boolean = controller.unlock()
    override suspend fun reloadSchedules(): Boolean   // fetch() ?: return false; controller.replaceSchedules(it); true
}
```

`KioskCommandHandler` lives in `commands/CommandChannel.kt`. A `200` with an empty set is a valid set (TC-029); `null`
(no network, not enrolled, non-200, unparsable) never touches the stores (FR-KIOSK-022, TC-023). No error is shown to the
person.

### `kiosk/LockSchedulesHttp.kt`

`class LockSchedulesHttp(http: OkHttpClient) { fun fetch(api: HttpUrl, deviceId: String): List<LockSchedule>? }`: `GET`
with path segments `lock-schedules` and the id (TC-024); `200` and `parseSchedules` ok → the set; else `null`; `IOException`
→ `null`. Blocking, called on the IO dispatcher by the `fetch` lambda of `LocatorApplication`
(`api = enrolment::sendingApi`, `deviceId = ::deviceId`; either `null` → `null`).

### `commands/CommandChannel.kt` (changes)

- `WireCommand` gains `val reason: String? = null`. `reason` is not interpreted: `schedule` and `manual` behave the same
  (FR-KIOSK-017, TC-013); an absent or unknown value too.
- `interface KioskCommandHandler { suspend fun lock(): Boolean; suspend fun unlock(): Boolean; suspend fun reloadSchedules(): Boolean }`
  and `@Volatile var kiosk: KioskCommandHandler?` next to `executor`.
- `companion object` adds `LOCK`, `UNLOCK`, `RELOAD_LOCK_SCHEDULES`. In `carryOut`, `when (command.type)` maps each to the
  handler (`?: false` when the handler is null, like the executor); the result goes through the existing `done.record`
  and ack path, so duplicates (`DoneCommands`), the WebSocket-then-HTTP ack and "ack after applying" hold unchanged
  (FR-KIOSK-018, FR-KIOSK-020, TC-012, TC-015, TC-018).

### `kiosk/KioskTexts.kt` (pure) and `KioskRefresher`

```kotlin
data class KioskTexts(val time: String, val date: String, val battery: String)
fun kioskTexts(nowMs: Long, zone: ZoneId, battery: Battery?): KioskTexts
class KioskRefresher(clock: Clock, zone: DeviceZone, battery: BatteryMonitor, ticker: Scheduler, render: (KioskTexts) -> Unit) {
    fun start(); fun stop()
}
```

- `time` = `HH:mm`; `date` = `EEEE, d 'de' MMMM` with `Locale("es")`, lower case as Java produces it (`martes, 23 de
  diciembre`); `battery` = `"85 %"`, `"85 % cargando"` when charging, empty when the level is unreadable (FR-KIOSK-002).
- `start` renders at once, starts `BatteryMonitor` (each change re-renders: within the 1 minute of FR-KIOSK-003) and
  schedules a tick through the existing `commands.Scheduler` at the next minute boundary (`60_000 - now % 60_000`),
  re-armed after each tick (FR-KIOSK-003, TC-034). `stop` cancels the tick and the monitor.

### Android adapters (root package and `kiosk/`, not JVM-tested)

- `ClockLockActivity` (`android.app.Activity`): `setContentView(R.layout.activity_clock_lock)` with three `TextView`s
  (`kiosk_time`, `kiosk_date`, `kiosk_battery`), no other view, no click listener. Immersive: `WindowCompat`-free
  `window.insetsController.hide(systemBars())` with `BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE` and
  `setDecorFitsSystemWindows(false)` (FR-KIOSK-001). Back: an `OnBackInvokedCallback` registered on
  `onBackInvokedDispatcher` that does nothing, and `onBackPressed()` overridden to do nothing (FR-KIOSK-004). It sets no
  `FLAG_KEEP_SCREEN_ON`, `FLAG_TURN_SCREEN_ON`, `setTurnScreenOn`, `setShowWhenLocked`, does not call
  `requestDismissKeyguard`, `startLockTask`, nor overrides `onKeyDown`/`dispatchKeyEvent` (FR-KIOSK-027, FR-KIOSK-028).
  `onResume`: `inFront = true` (a `@Volatile` flag on a companion), start the `KioskRefresher` with `AndroidBatteryMonitor`
  and `MainLooperScheduler`; `onPause`: `inFront = false`, stop it. `onNewIntent` does nothing (a second `show()` while
  one exists reuses the instance, FR-KIOSK-005). Companion `finishIfShown()` posts `finish()` to the main thread
  (FR-KIOSK-007).
- Manifest entry: `launchMode="singleInstance"`, `excludeFromRecents="true"`, `exported="false"`, `taskAffinity=""`,
  `noHistory` not set (so Home does not destroy a showing kiosk; the next apply brings it back).
- `AndroidKioskSurface(context) : KioskSurface`: `isInFront = ClockLockActivity.inFront`; `show()` →
  `Settings.canDrawOverlays(context)` else `false`; then `startActivity(Intent(context, ClockLockActivity).addFlags(
  FLAG_ACTIVITY_NEW_TASK))`, `SecurityException`/`ActivityNotFoundException` → `false`; `hide()` →
  `ClockLockActivity.finishIfShown()`. Shown over a lock screen is not requested; with the screen off the start does not
  wake it (FR-KIOSK-028).
- `AndroidChangeAlarm(context) : ChangeAlarm`: a `PendingIntent.getBroadcast` with explicit `KioskReceiver` and action
  `com.jorge.locator.action.KIOSK_CHANGE`, `FLAG_IMMUTABLE | FLAG_UPDATE_CURRENT`. `canScheduleExact` =
  `AlarmManager.canScheduleExactAlarms()`; `arm(at, true)` = `setExactAndAllowWhileIdle(RTC_WAKEUP, at, pi)`;
  `arm(at, false)` = `setAndAllowWhileIdle(RTC_WAKEUP, at, pi)`; `cancel` = `alarm.cancel(pi)`.
- `KioskReceiver` (manifest, `exported="false"`, actions `KIOSK_CHANGE`, `android.intent.action.TIME_SET`,
  `android.intent.action.TIMEZONE_CHANGED`): `(context.applicationContext as LocatorApplication).kioskController.reevaluate()`
  on any of them. A manifest receiver wakes the process, so a change applies with no service (FR-KIOSK-014).
- `DeviceZone` adapter: `ZoneId.systemDefault()` read at each call (the JVM default follows Android's zone; tests inject
  their own).
- `LocatorApplication`: builds `kioskController` (stores on `filesDir`, `AndroidKioskSurface`, `AndroidChangeAlarm`,
  `WallClock`) and `kiosk = Kiosk(kioskController) { withContext(Dispatchers.IO) { fetch } }`. Exposes both.
- `LocationService.onCreate`: after the command channel is set, `commands.kiosk = kiosk` and
  `scope.launch(Dispatchers.IO) { kiosk.onServiceStarted() }`; `onDestroy` sets `commands.kiosk = null`. Because
  `onServiceStarted` calls `reevaluate()` first and synchronously, the stored state shows before the network answers
  (FR-KIOSK-022, TC-022). The service, tracking, one-shot, queue and command code paths do not read the kiosk
  (FR-KIOSK-029).

### `AndroidManifest.xml`

```xml
<uses-permission android:name="android.permission.SCHEDULE_EXACT_ALARM" />
<uses-permission android:name="android.permission.SYSTEM_ALERT_WINDOW" />
...
<activity android:name=".kiosk.ClockLockActivity" android:exported="false" android:launchMode="singleInstance"
    android:excludeFromRecents="true" android:taskAffinity="" />
<receiver android:name=".kiosk.KioskReceiver" android:exported="false">
    <intent-filter>
        <action android:name="com.jorge.locator.action.KIOSK_CHANGE" />
        <action android:name="android.intent.action.TIME_SET" />
        <action android:name="android.intent.action.TIMEZONE_CHANGED" />
    </intent-filter>
</receiver>
```

`res/layout/activity_clock_lock.xml`: a centred vertical `LinearLayout` on a black background with the three `TextView`s
(large white time, medium date, small battery). Texts have no `@string` (they are set from code); the layout contains no
button, input or `clickable`/`focusable` attribute (FR-KIOSK-002, TC-033).

## State and transitions

| Event | Calls | Effect |
| --- | --- | --- |
| Service start / process start | `Kiosk.onServiceStarted` | `reevaluate()`; then fetch; `200` and different set → `replaceIfDifferent`. |
| Alarm, `TIME_SET`, `TIMEZONE_CHANGED` | `KioskReceiver` | `reevaluate()`. |
| `LOCK` / `UNLOCK` | `CommandChannel` → `Kiosk.lock/unlock` | save order, `reevaluate()`, ack `ok` or `error` (show refused). |
| `RELOAD_LOCK_SCHEDULES` | `Kiosk.reloadSchedules` | fetch; `200` → `replaceSchedules`, ack `ok`; else ack `error`, nothing changes. |

## Validation and errors

| Situation | Behaviour |
| --- | --- |
| Show refused (no `SYSTEM_ALERT_WINDOW`, Android refuses the start) | `lock()` returns `false`, ack `error`, order kept, retried at the next `reevaluate()`. Nothing shown to the person. |
| Schedules file unreadable / garbage | No stored schedules; kiosk `NORMAL` unless an order says otherwise; no crash. |
| Order file unreadable | No order. |
| Fetch: no network, not enrolled, non-200, unparsable | Stored schedules and order untouched (`null`). |
| Disk write fails | The value stays in memory; applied; lost on process death. |
| Command with unknown `reason` or none | Treated as any other reason. |
| Handler absent (service not running) | Ack `error`, like an absent executor. |
| `SCHEDULE_EXACT_ALARM` denied | `setAndAllowWhileIdle`; the change applies, possibly later than 1 minute (FR-KIOSK-026). |

## Concurrency

`KioskController` is `@Synchronized`; every entry point (main-thread receivers, IO-thread commands, the start-up
coroutine) takes the same monitor, and the surface calls inside it are non-blocking (`startActivity`, a posted
`finish`). Store reads and writes are tiny and happen under the monitor. `Kiosk.reloadSchedules` fetches outside the
monitor and then takes it for the replacement. Time is read once per `reevaluate()`, so one decision uses one `now`.
Tests inject `Clock`, `DeviceZone`, `Scheduler`; nothing sleeps.

## Compatibility

- minSdk 31, target 34: `canScheduleExactAlarms` API 31, `setExactAndAllowWhileIdle` API 23, `insetsController` API 30,
  `OnBackInvokedDispatcher` API 33 (guarded; `onBackPressed` covers 31 and 32).
- Android 14 revokes nothing for `SCHEDULE_EXACT_ALARM` granted with `appops` by root; the README gives the commands.
- Background activity starts: the app relies on `SYSTEM_ALERT_WINDOW` being allowed to start activities from the
  background. If the reference device refuses, the show fails (`false`) and the checklist reports it. Risk accepted;
  the fallback is not specified here.
- Allow-while-idle alarms are rate-limited in Doze (about once per 9 minutes per app); the 1-minute bound of FR-KIOSK-014
  in Doze is checked on the device (manual follow-up 1), and deployment may add the app to the device-idle allowlist
  (manual follow-up 2).
- Existing installs: new files are created on first write; no data to migrate. Rollback: remove the activity and
  receiver; the two files are inert.

## Files to change

| File | Change |
| --- | --- |
| `apps/locator/app/src/main/java/com/jorge/locator/kiosk/Schedules.kt` | New: `LockSchedule`, parse, `covered`, `nextChange`, `changedBetween`. |
| `apps/locator/app/src/main/java/com/jorge/locator/kiosk/Stores.kt` | New: `ScheduleStore`, `OrderStore`, `Order`. |
| `apps/locator/app/src/main/java/com/jorge/locator/kiosk/KioskController.kt` | New: interfaces and controller. |
| `apps/locator/app/src/main/java/com/jorge/locator/kiosk/Kiosk.kt` | New: commands and fetch logic. |
| `apps/locator/app/src/main/java/com/jorge/locator/kiosk/LockSchedulesHttp.kt` | New: the `GET`. |
| `apps/locator/app/src/main/java/com/jorge/locator/kiosk/KioskTexts.kt` | New: texts and refresher. |
| `apps/locator/app/src/main/java/com/jorge/locator/kiosk/ClockLockActivity.kt` | New: activity. |
| `apps/locator/app/src/main/java/com/jorge/locator/kiosk/AndroidKiosk.kt` | New: `AndroidKioskSurface`, `AndroidChangeAlarm`, `KioskReceiver`. |
| `apps/locator/app/src/main/java/com/jorge/locator/commands/CommandChannel.kt` | `reason`, `KioskCommandHandler`, three command types. |
| `apps/locator/app/src/main/java/com/jorge/locator/LocatorApplication.kt` | Builds and exposes the controller and `Kiosk`. |
| `apps/locator/app/src/main/java/com/jorge/locator/LocationService.kt` | Sets/clears `commands.kiosk`; starts `onServiceStarted`. |
| `apps/locator/app/src/main/res/layout/activity_clock_lock.xml` | New: three text views. |
| `apps/locator/app/src/main/AndroidManifest.xml` | Two permissions, activity, receiver. |
| `apps/locator/README.md` | Kiosk section, root commands, checklist (FR-KIOSK-030). Outside `app/src`: manual follow-up 3 if the code stages cannot edit it; TC-041 fails until it lands. |

`LocationServiceCore`, the tracker, one-shot, queue, enrolment and the status screen do not change.

## Test files

All under `apps/locator/app/src/test/java/com/jorge/locator/`. JUnit 4, `runTest`, `TemporaryFolder`, MockWebServer.
A shared `kiosk/KioskHarness.kt` (not a test file) provides `FakeKioskSurface` (records `shows`, `hides`, `isInFront`,
`allowShow`, refuses when `allowShow = false`), `FakeChangeAlarm` (records the last `arm(at, exact)`, `cancel`,
`exactAllowed`), a settable `Clock` and `DeviceZone`, a `ScheduleStore`/`OrderStore` on a temporary folder, and the
schedule shorthand `S(days, start, end)`. Dates are fixed instants (5 January 2026 is a Monday; the last Sundays of
March and October 2026 are 29 March and 25 October). Ids are `device-test-1`, `cmd-N`.

| File | Test cases | Level |
| --- | --- | --- |
| `kiosk/ScheduleEvaluationTest.kt` | TC-003, TC-004, TC-005 | unit |
| `kiosk/KioskScheduleTest.kt` | TC-001, TC-002, TC-008, TC-017, TC-042 | integration (controller, stores, MockWebServer for the flow) |
| `kiosk/KioskAlarmTest.kt` | TC-006, TC-007, TC-011 | unit |
| `kiosk/KioskZoneTest.kt` | TC-009, TC-010 | integration |
| `kiosk/KioskOrderTest.kt` | TC-013, TC-014, TC-019, TC-044 | unit |
| `kiosk/KioskReapplyTest.kt` | TC-035, TC-036, TC-038 | integration |
| `kiosk/KioskCommandTest.kt` | TC-012, TC-015, TC-016, TC-018 | integration (`CommandChannel`, MockWebServer WebSocket and HTTP) |
| `kiosk/KioskRestartTest.kt` | TC-020, TC-021, TC-028 | integration |
| `kiosk/KioskSyncTest.kt` | TC-022 to TC-027, TC-029 | integration (MockWebServer; delayed response for TC-022) |
| `kiosk/KioskTextsTest.kt` | TC-032, TC-034 | unit |
| `kiosk/KioskActivityTest.kt` | TC-031 (activity part), TC-033, TC-037, TC-039 | unit: parses `AndroidManifest.xml` and `activity_clock_lock.xml`, scans `ClockLockActivity.kt` source for the forbidden calls |
| `ManifestTest.kt` (edited) | TC-030, TC-031 (manifest part) | unit: `ALLOWED_PERMISSIONS` gains the two; `activity` and `receiver` attributes asserted |
| `foreground/KioskCoexistenceTest.kt` | TC-040 | integration: same run with the fake surface in front and hidden |
| `kiosk/KioskDocsTest.kt` | TC-041, TC-043 | unit: reads `apps/locator/README.md` and every test source |

Notes: the source scans (TC-031, TC-037, TC-039, TC-043) resolve paths from the `app` module working directory
(`src/main/...`, `../README.md`). "The surface records visible" in TC-001/TC-002 is `isInFront` after the controller ran;
the fake sets it on `show()` and clears it on `hide()`. TC-036 counts `shows`/`hides`/`arm` calls per trigger. TC-042
reuses `KioskScheduleTest` with the MockWebServer shut down.

## Requirement map

| TS | Covers | Statement |
| --- | --- | --- |
| TS-KIOSK-001 | FR-KIOSK-001, 004, 005, 006 | `ClockLockActivity`: immersive, Back swallowed, `singleInstance`, `excludeFromRecents`, `exported=false`. |
| TS-KIOSK-002 | FR-KIOSK-002, 003 | `kioskTexts` and `KioskRefresher` (24 h, Spanish date, battery, minute tick); layout with three text views. |
| TS-KIOSK-003 | FR-KIOSK-008, 009, 010, 011, 013, 015 | `covered`/`nextChange`/`changedBetween` over boundaries in the device zone; DST by `getValidOffsets`/`getTransition`. |
| TS-KIOSK-004 | FR-KIOSK-012, 007 | `KioskController.reevaluate` is the one decision point; show if not in front, hide if in front. |
| TS-KIOSK-005 | FR-KIOSK-014, 026 | `ChangeAlarm` re-armed at the next boundary after each `reevaluate`; exact when allowed, else inexact; `KioskReceiver` runs without the service. |
| TS-KIOSK-006 | FR-KIOSK-016 | `TIME_SET`/`TIMEZONE_CHANGED` call `reevaluate`; an order ends when a boundary lies in `(order.at, now]` in the new zone. |
| TS-KIOSK-007 | FR-KIOSK-017, 018, 019, 020 | `LOCK`/`UNLOCK` set a persisted `Order`; ack from the result of `reevaluate`; duplicates by `DoneCommands`. |
| TS-KIOSK-008 | FR-KIOSK-021 | `OrderStore` + the same `changedBetween` rule at start. |
| TS-KIOSK-009 | FR-KIOSK-022, 023, 024, 025 | `Kiosk.onServiceStarted`/`reloadSchedules`, `LockSchedulesHttp`, `ScheduleStore` (atomic, unreadable = none). |
| TS-KIOSK-010 | FR-KIOSK-026 | Manifest permissions and `ManifestTest` allowed list. |
| TS-KIOSK-011 | FR-KIOSK-027, 028, 029 | No flags, no key handling, no lock task, no wake; re-show on re-apply; no code path of the service reads the kiosk. |
| TS-KIOSK-012 | FR-KIOSK-030 | `apps/locator/README.md` section and checklist. |

## Refactoring

None beyond adding to `CommandChannel.carryOut` (a `when` branch per type). Risk low; `CommandChannelTest` and
`DoneCommandsTest` must pass untouched.

## Manual follow-ups

1. Run the README checklist on the reference device (immersive look, Recents, emergency call, alarm, audio, screen-off,
   Doze timing, background start with `SYSTEM_ALERT_WINDOW`, reboot inside a slot); the factory has no device. Sensitive
   change: human review before merge.
2. Deployment (and later the agent, a separate issue) grants `SCHEDULE_EXACT_ALARM` and `SYSTEM_ALERT_WINDOW` after
   install and updates. If Doze delays the alarm on the reference device, add `su -c cmd deviceidle whitelist
   +com.jorge.locator` in the deployment, not in the locator.
3. If the code stages cannot edit `apps/locator/README.md`, a human adds the section of FR-KIOSK-030; TC-041 is written
   against the required text and stays valid.
