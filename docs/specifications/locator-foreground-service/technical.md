# Technical specification: locator foreground service

Functional specification: `functional.md` (this folder). Origin: issue #30 (parent #1). Use cases:
`docs/use-cases/locator-foreground-service/` (UC-FGSERVICE-001 to UC-FGSERVICE-007). Test cases:
`docs/changes/2026-12-01-2018-issue-30-1-locator-servicio-en-primer-plano-con/testcases.md` (TC-052 – TC-054, TC-056,
TC-059 redefined; TC-061 – TC-108). Decision: ADR 0005 (always on, never hidden). Corrects TS-ONESHOT-016 of
`../locator-one-shot/technical.md`.

> **Change (2026-12-02, #83):** `IDLE_TEXT` is «Rastreo activo» (TS-FGSERVICE-003); the manifest declares ten
> permissions, adding `ACTIVITY_RECOGNITION` (TS-FGSERVICE-014, TS-FGSERVICE-015); idle is no longer "no location
> request": the core owns the continuous-tracking `Tracker`, started whenever it runs with location and notifications
> and stopped only on its stop path (`../locator-tracking/technical.md`, TS-TRACKING-002, TS-TRACKING-018).

## Prerequisites

None missing. #26 (one-shot, `LocationService`, `OneShot`, `LastFixCache`, fakes) is merged on `main`. No new
dependency: everything below uses the Android SDK, `androidx.core`, coroutines and the JDK XML parser
(`javax.xml.parsers`) already available to app and JVM tests.

## Tiers

| Tier | Change |
| --- | --- |
| Locator domain (new `foreground` package, plain Kotlin) | New `LocationServiceCore`: the service's state (stopped / idle / busy), start classification, notification text, permission rules and restart policy. JVM-tested through a fake notification surface. |
| Locator Android adapters | `LocationService` becomes a thin adapter over the core (notification rendering, `startForeground`, `stopSelf`, `START_STICKY`). New `BootReceiver`. |
| Locator manifest | Adds `INTERNET` and `RECEIVE_BOOT_COMPLETED` and the boot receiver. |
| Locator persistence | Not affected: `last.json` as in #26; the core writes `no_fix` through the same `LastFixCache`. No migration. |
| Locator UI | Not affected: the status screen has no action and already shows the permission rows (FR-LOCSTATUS-005). |
| Locator network | Not affected: nothing is sent; `INTERNET` is only declared (FR-FGSERVICE-007). |
| Server, agent | Not affected: issue `[#1]`, locator only. Granting and policy-fixing permissions is deployment and agent work (#3). |
| CI | Not affected: the locator workflow already runs `assembleDebug lintDebug testDebugUnitTest`, which builds the merged manifest the manifest test reads. |

## Technical requirements

| ID | FR | Requirement |
| --- | --- | --- |
| TS-FGSERVICE-001 | FR-FGSERVICE-001, FR-FGSERVICE-003, FR-FGSERVICE-015 | One notification id (`NOTIFICATION_ID = 1`) for the whole app. Every show, text change and re-show uses it; the locator posts no other notification. Rendered with `setForegroundServiceBehavior(FOREGROUND_SERVICE_IMMEDIATE)` so Android 12+ does not delay it. |
| TS-FGSERVICE-002 | FR-FGSERVICE-002, FR-FGSERVICE-018 | The core picks the foreground type: `LOCATION` when fine or coarse location is granted, else `SHORT_SERVICE` (only reachable for a fix start without location, which stops when its one-shot ends). The manifest keeps `foregroundServiceType="location\|shortService"`. |
| TS-FGSERVICE-003 | FR-FGSERVICE-012 | Texts are `const val`s: `IDLE_TEXT = "Atalaya activo"`, `BUSY_TEXT = "Obteniendo la ubicación"`. The core shows `BUSY_TEXT` when a fix start is accepted and `IDLE_TEXT` when the one-shot's `Deferred` completes (report produced, cache written or attempted), with the service kept running. |
| TS-FGSERVICE-004 | FR-FGSERVICE-013 | Channel `location`, name `Ubicación`, importance `LOW`. `ServiceNotification` carries only `id`, `channel`, `text`, `actions` (always empty), `expandedText` (always null) and `showsTime` (always false); the adapter renders exactly those (text as content title, no content text, no style, `setShowWhen(false)`, no actions, `setOnlyAlertOnce(true)`, `setOngoing(true)`, small icon `android.R.drawable.ic_menu_mylocation`). The old `oneshot` channel of #26 is deleted in `onCreate`. |
| TS-FGSERVICE-005 | FR-FGSERVICE-014 | The notification's `deleteIntent` is `PendingIntent.getService(..., Intent(LocationService).setAction(ACTION_DISMISSED), FLAG_IMMUTABLE)`. That start is classified as a dismissal: when running, the core shows the current notification again (same id, current text); when stopped, it ends the start the dismissal caused (`surface.stop()`, which calls `stopSelf`) and returns `DO_NOT_RESTART` (`START_NOT_STICKY`), so the service never stays started without a notification. The adapter does not treat a dismissal start as a `startForegroundService` start. |
| TS-FGSERVICE-006 | FR-FGSERVICE-016, FR-FGSERVICE-005, FR-FGSERVICE-006 | Start classification (`StartIntent?` → kind): `null` → restart; action `ACTION_BOOT` → boot; action `ACTION_DISMISSED` → dismissal; anything else (no action = the shell command; any other action or extras, `STOP` included) → fix start. No kind stops the service; extras are never read. |
| TS-FGSERVICE-007 | FR-FGSERVICE-006, FR-ONESHOT-021 | A fix start calls `OneShot.request()`; the core watches a returned `Deferred` once (identity check), so a start that joins the in-flight one-shot neither starts another nor schedules a second end. A start after the one-shot ended gets a new one. |
| TS-FGSERVICE-008 | FR-FGSERVICE-004, FR-FGSERVICE-017 | Boot and restart never call `OneShot.request()` or the cache. With both permissions and the service stopped they show `IDLE_TEXT` in the foreground; while running they only renew the foreground with the current notification (a boot during a one-shot keeps `BUSY_TEXT`). |
| TS-FGSERVICE-009 | FR-FGSERVICE-017 | `onStart` always returns `AfterKill.RESTART`; the adapter maps it to `START_STICKY`, so Android restarts the service with a `null` intent after a kill. An in-flight one-shot dies with its process scope and is not resumed. |
| TS-FGSERVICE-010 | FR-FGSERVICE-018 | Fix start with notifications granted and location missing: foreground `BUSY_TEXT` with type `SHORT_SERVICE`, the one-shot runs (sources return `null` without permission → `no_fix`), and when it ends the core calls `surface.stop()` (notification removed, service stopped). Boot or restart without location: `surface.stop()` without showing anything. |
| TS-FGSERVICE-011 | FR-FGSERVICE-019 | Fix start without notifications: no source request; `cache.write(null)` synchronously, then `surface.stop()`. Boot or restart without notifications: `surface.stop()`, no cache write. |
| TS-FGSERVICE-012 | FR-FGSERVICE-016, FR-FGSERVICE-018, FR-FGSERVICE-019 | When a one-shot ends the core re-reads the permissions: both granted → idle; otherwise → `surface.stop()`. A dismissal arriving after a stop shows nothing. |
| TS-FGSERVICE-013 | FR-FGSERVICE-004 | `BootReceiver` (manifest `.BootReceiver`, `exported="true"`, filter `android.intent.action.BOOT_COMPLETED`, a protected broadcast only the system sends) ignores any other action, and calls `startForegroundService(Intent(LocationService).setAction(ACTION_BOOT))` only when `LocationServiceCore.canRunIdle(permissions)` is true, so a boot without permissions never posts a notification. |
| TS-FGSERVICE-014 | FR-FGSERVICE-007, FR-FGSERVICE-008 | `AndroidManifest.xml` declares exactly the nine permissions of FR-FGSERVICE-007 (adds `INTERNET` and `RECEIVE_BOOT_COMPLETED`). No service type other than `location` and `shortService`. |
| TS-FGSERVICE-015 | FR-FGSERVICE-009 | A JVM test parses the final merged manifest `build/intermediates/merged_manifests/debug/processDebugManifest/AndroidManifest.xml` (relative to the Gradle test working directory, the `app` module) with `javax.xml.parsers.DocumentBuilderFactory` (namespace aware) and checks it with a pure checker that also runs on inline fixture strings. A missing file fails the test with the path in the message. |
| TS-FGSERVICE-016 | FR-FGSERVICE-020 | `LocationServiceCore` and its collaborators (`NotificationSurface`, `PermissionState`, `OneShot`, `LastFixCache`, `Clock`, the scope) have no `android.*` in their signatures. Tests run it under `runTest` with `VirtualClock`; nothing sleeps. |
| TS-FGSERVICE-017 | FR-FGSERVICE-010, FR-FGSERVICE-011, FR-FGSERVICE-021, FR-ONESHOT-023 | `apps/locator/README.md`: "Location service" section, permission deployment commands, updated one-shot text and manual checklist (below). |

## Components

All under `apps/locator/app/src/main/java/com/jorge/locator/`.

### `foreground/` (plain Kotlin, JVM-testable)

```kotlin
// NotificationSurface.kt
data class Channel(val id: String, val name: String, val importance: Importance)
enum class Importance { LOW, DEFAULT, HIGH }

data class ServiceNotification(
    val id: Int,
    val channel: Channel,
    val text: String,
    val actions: List<String> = emptyList(),
    val expandedText: String? = null,
    val showsTime: Boolean = false,
)

enum class ForegroundType { LOCATION, SHORT_SERVICE }

/** What Android does with the service and its notification. */
interface NotificationSurface {
    /** Runs the service in the foreground showing [notification] (same id replaces it). */
    fun startForeground(notification: ServiceNotification, type: ForegroundType)
    /** Shows or updates [notification] while the service runs. */
    fun show(notification: ServiceNotification)
    /** Removes the notification and stops the service. */
    fun stop()
}

// LocationServiceCore.kt
/** A start as Android delivers it; `null` in [LocationServiceCore.onStart] is the restart after a kill. */
data class StartIntent(val action: String? = null, val extraKeys: Set<String> = emptySet())

enum class AfterKill { RESTART, DO_NOT_RESTART }

class LocationServiceCore(
    source: LocationSource,
    device: DeviceState,
    private val cache: LastFixCache,
    clock: Clock,
    private val permissions: PermissionState,   // com.jorge.locator.status.PermissionState
    private val surface: NotificationSurface,
    private val scope: CoroutineScope,
) {
    fun onStart(intent: StartIntent?): AfterKill
    companion object {
        const val ACTION_BOOT = "com.jorge.locator.action.BOOT"
        const val ACTION_DISMISSED = "com.jorge.locator.action.NOTIFICATION_DISMISSED"
        const val NOTIFICATION_ID = 1
        const val IDLE_TEXT = "Atalaya activo"
        const val BUSY_TEXT = "Obteniendo la ubicación"
        val CHANNEL = Channel("location", "Ubicación", Importance.LOW)
        /** Location (fine or coarse) and notifications granted. */
        fun canRunIdle(permissions: PermissionState): Boolean
    }
}
```

The core builds its own `OneShot(source, device, cache, clock, scope)`, so the one-shot and the core share the scope
(TC-078 drops both by cancelling it). `PermissionState` is reused from `status/` (same interface the status screen
uses; `FakePermissionState` already exists).

#### State and transitions

State: `STOPPED` (initial), `IDLE`, `BUSY`; `watched: Deferred<Report>?`. `loc` = fine or coarse granted,
`notif` = `POST_NOTIFICATIONS` granted. `fg(text)` = `surface.startForeground(notification(text), type)` with type
`LOCATION` if `loc` else `SHORT_SERVICE`.

| Start kind | Condition | Effect |
| --- | --- | --- |
| fix | `!notif` | `cache.write(null)`; `surface.stop()`; state `STOPPED`. No `OneShot.request()`. |
| fix | `notif` | state `BUSY`; `fg(BUSY_TEXT)`; `d = oneShot.request()`; if `d !== watched`: `watched = d`, `scope.launch { d.join(); ended(d) }`. |
| boot, restart | state `STOPPED`, `canRunIdle` | state `IDLE`; `fg(IDLE_TEXT)`. |
| boot, restart | state `STOPPED`, not `canRunIdle` | `surface.stop()`; nothing shown. |
| boot, restart | running | `fg(current text)` (renews the foreground for `startForegroundService`; same id). |
| dismissal | running | `surface.show(current notification)`. |
| dismissal | `STOPPED` | nothing. |

`ended(d)`: ignore unless `d === watched`; `watched = null`; if `canRunIdle` → state `IDLE`, `surface.show(IDLE_TEXT)`;
else state `STOPPED`, `surface.stop()`. `d.join()` returns also when the one-shot failed, so an unexpected exception
still ends in idle or stop. Every `onStart` returns `AfterKill.RESTART`.

### `LocationService.kt` (root package, Android adapter, not JVM-tested)

- `onCreate`: create channel `CHANNEL` (`IMPORTANCE_LOW`), `deleteNotificationChannel("oneshot")`;
  `scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)`; source selection unchanged
  (TS-ONESHOT-017); `core = LocationServiceCore(source, AndroidDeviceState(this), LastFixCache(filesDir), WallClock,
  ServicePermissions(this), surface, scope)`.
- `onStartCommand(intent, flags, startId)`: `val start = intent?.let { StartIntent(it.action,
  it.extras?.keySet().orEmpty()) }`; `return when (core.onStart(start)) { RESTART -> START_STICKY; DO_NOT_RESTART ->
  START_NOT_STICKY }`.
- Surface (private inner object):
  - `startForeground(n, type)`: `startForeground(n.id, build(n), type.toServiceInfo())` (`LOCATION` →
    `FOREGROUND_SERVICE_TYPE_LOCATION`; `SHORT_SERVICE` → `FOREGROUND_SERVICE_TYPE_SHORT_SERVICE` on API 34+, else
    `FOREGROUND_SERVICE_TYPE_LOCATION`). On `SecurityException` or `IllegalStateException`
    (`ForegroundServiceStartNotAllowedException`) it calls `stopSelf()`: a service that cannot be visible does not run
    (ADR 0005).
  - `show(n)`: `NotificationManager.notify(n.id, build(n))`.
  - `stop()`: if the current start came with a non-null intent (it may come from `startForegroundService`) and the
    service never reached the foreground in this instance, first satisfy Android's contract (a service started that way
    must call `startForeground` or the app crashes) with `startForeground(id, build(IDLE), SHORT_SERVICE)` inside
    `try`. Then `stopForeground(STOP_FOREGROUND_REMOVE)` and `stopSelf()` in the same main-thread turn, so nothing
    stays visible (without notifications permission nothing is shown at all; boot without permissions never starts
    the service, TS-FGSERVICE-013).
  - `build(n)`: as TS-FGSERVICE-004, with the `deleteIntent` of TS-FGSERVICE-005.
- `onDestroy`: `scope.cancel()`. `onBind` returns `null`. No `onTaskRemoved` override, no stop action anywhere.
- `ServicePermissions(context) : PermissionState` (`internal`, same file): delegates to `AndroidPermissionState`, except
  `POST_NOTIFICATIONS`, which is granted only when the permission is granted, `areNotificationsEnabled()` is true and
  channel `location` is not blocked (importance not `NONE`), so a blocked channel counts as missing notifications.

### `BootReceiver.kt` (root package, Android adapter)

`class BootReceiver : BroadcastReceiver()`: on `Intent.ACTION_BOOT_COMPLETED`, if
`LocationServiceCore.canRunIdle(ServicePermissions(context))` start the service with `ACTION_BOOT` via
`context.startForegroundService`; otherwise do nothing. `ServicePermissions` is `internal` (in `LocationService.kt`) so
both files use it.

### `AndroidManifest.xml`

```xml
<uses-permission android:name="android.permission.INTERNET" />
<uses-permission android:name="android.permission.RECEIVE_BOOT_COMPLETED" />
...
<receiver
    android:name=".BootReceiver"
    android:exported="true">
    <intent-filter>
        <action android:name="android.intent.action.BOOT_COMPLETED" />
    </intent-filter>
</receiver>
```

The service element is unchanged (`exported="false"`, `location|shortService`). The androidx-generated
`com.jorge.locator.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION` and the profileinstaller receiver's
`android:permission="android.permission.DUMP"` (a protection attribute, not a `uses-permission`) stay.

### Manifest checker (test code)

In the test source set: `checkManifest(xml: String): List<String>` returns violations (empty = accepted). Declared
permissions = `android:name` of `uses-permission` and `uses-permission-sdk-23` elements, minus names starting with
`com.jorge.locator.`. Violations: each declared name not in the allowed nine (named), each allowed name missing (named
`missing <NAME>`), each forbidden name of FR-FGSERVICE-008/TC-090, each `service` whose `android:foregroundServiceType`
contains `camera`, `microphone` or `phoneCall` (named by the type). Fixtures (TC-091, TC-092) are inline strings.

### `apps/locator/README.md`

- Opening paragraph: the app runs an always-on location service besides the status screen.
- "Location service" section: always on as a location foreground service with one silent notification («Atalaya
  activo», «Obteniendo la ubicación» during a one-shot), shown again when dismissed, no other notification; starts at
  boot (`BOOT_COMPLETED`) and restarts by itself after Android kills the process (sticky, no one-shot); no command,
  action or button stops it; force-stop and uninstall are outside the locator (deployment and agent, #3); start and fix
  from a root shell and read `last.json`; behaviour without location or notifications permission; the nine declared
  permissions.
- "Permissions (deployment)" section, root commands (fake-free: only the package name), applied by deployment and the
  agent (#3):
  - `su -c pm grant com.jorge.locator android.permission.ACCESS_FINE_LOCATION` and the same for
    `ACCESS_COARSE_LOCATION`, `ACCESS_BACKGROUND_LOCATION`, `POST_NOTIFICATIONS`;
  - check: `su -c dumpsys package com.jorge.locator`, runtime permissions section shows `granted=true`;
  - to revoke for testing: stop the agent's watchdog, then `pm revoke`.
  - Changed by #3: `policy-fixed` was dropped, because the reference device refuses it from the shell and admits no
    device owner. The agent grants a revoked permission again instead (`agent/README.md`).
- One-shot section: the notification returns to «Atalaya activo» instead of disappearing.
- Tests paragraph: adds the fake notification surface and the manifest check on the merged debug manifest.
- Manual checklist: steps 8, 10 and 12 rewritten per TC-052, TC-054, TC-056 (no step says the notification
  disappears, TC-059), and new steps for TC-095 – TC-104.

## Validation and errors

| Situation | Behaviour |
| --- | --- |
| Start with an unknown action or extras | Fix start; never a stop (TS-FGSERVICE-006). |
| Location missing at a fix start | Visible one-shot with `SHORT_SERVICE`, `no_fix`, then stop. |
| Notifications missing (or app notifications off, or channel blocked) | No location request; `no_fix` on a fix start; stop. |
| Cache unwritable | `write` returns `false`; the one-shot still ends; idle (or stop without permissions). |
| `OneShot` fails unexpectedly | `join` returns; idle or stop as for a normal end. |
| `startForeground` refused by Android (background start not allowed, type prerequisite missing) | Adapter stops the service; never runs without notification. |
| Dismissal after the service stopped | Ignored. |

## Persistence

Unchanged: `last.json` as in `../locator-one-shot/technical.md`. Boot, restart and dismissal never write it.

## Concurrency

- The adapter's scope is `Dispatchers.Main.immediate`: `onStartCommand`, the core, the one-end watcher and every
  surface call run on the main thread, so the core needs no lock and surface calls keep Android's order. `OneShot`
  runs on the same scope; its only blocking work is the `last.json` write (under 100 bytes, app-private storage),
  accepted on the main thread. This replaces the `Dispatchers.IO` scope of #26.
- Tests use the `TestScope`'s `backgroundScope`: single-threaded virtual time.
- One `OneShot` per service instance; a restart creates a new instance, core and `OneShot`.

## Compatibility

- minSdk 31, target 34. `FOREGROUND_SERVICE_IMMEDIATE`, `PendingIntent.FLAG_IMMUTABLE`, `NotificationChannel`: API
  31+. `FOREGROUND_SERVICE_TYPE_SHORT_SERVICE`: API 34, guarded.
- Android 14 lets the person swipe away an ongoing foreground notification; the `deleteIntent` re-shows it. The app
  holds a foreground service, so starting its own service from the `deleteIntent` is allowed.
- Starting a location foreground service from the background (boot, sticky restart) needs
  `ACCESS_BACKGROUND_LOCATION`; `BOOT_COMPLETED` is an exemption from the background start restriction. A sticky
  restart may still be refused on some builds; the adapter then stops (TS-FGSERVICE-009 holds in the core; the device
  result is checked by TC-100). If TC-100 fails on the reference device, the deployment can add the app to the
  device-idle allowlist (manual follow-up 3).
- Existing installs: the `oneshot` channel is deleted; the `location` channel is new, so its `LOW` importance applies.
- The status screen and `StatusActivity` are unchanged.

## Files to change

| File | Change |
| --- | --- |
| `apps/locator/app/src/main/java/com/jorge/locator/foreground/NotificationSurface.kt` | New: `Channel`, `Importance`, `ServiceNotification`, `ForegroundType`, `NotificationSurface`. |
| `apps/locator/app/src/main/java/com/jorge/locator/foreground/LocationServiceCore.kt` | New: `StartIntent`, `AfterKill`, `LocationServiceCore`. |
| `apps/locator/app/src/main/java/com/jorge/locator/LocationService.kt` | Rewritten as adapter over the core; `ServicePermissions`. |
| `apps/locator/app/src/main/java/com/jorge/locator/BootReceiver.kt` | New. |
| `apps/locator/app/src/main/AndroidManifest.xml` | `INTERNET`, `RECEIVE_BOOT_COMPLETED`, boot receiver. |
| `apps/locator/README.md` | Service section, permission commands, one-shot text, tests paragraph, checklist. |

`OneShot`, `LastFixCache`, the sources, `strings.xml`, the status screen, `build.gradle.kts` and
`libs.versions.toml` do not change.

## Test files

All under `apps/locator/app/src/test/java/com/jorge/locator/`. JUnit 4, `runTest`, `TemporaryFolder`.

| File | Test cases | Level |
| --- | --- | --- |
| `foreground/LocationServiceCoreTest.kt` | TC-061 – TC-080 | unit (JVM), `LocationServiceCore.onStart` with fakes and a real `LastFixCache` on a temporary folder |
| `foreground/WithoutPermissionTest.kt` | TC-081 – TC-088 | unit (JVM), same harness |
| `foreground/ServiceHarness.kt` | — | Helpers: build a core on `backgroundScope` with `clockAtT0()`, start kinds (`SHELL = StartIntent()`, `BOOT = StartIntent(ACTION_BOOT)`, `DISMISSAL = StartIntent(ACTION_DISMISSED)`, restart = `null`), `PREV` written to the folder |
| `ManifestTest.kt` | TC-089 – TC-094 | integration (JVM): merged debug manifest and inline fixtures, through `checkManifest` |
| `Fakes.kt` | — | Adds `FakeNotificationSurface`; `FakeLocationSource` gains `requests` (all three operations); manual-case note extended |
| `apps/locator/README.md` | TC-059, TC-105 – TC-107 | documentation check at review |
| — | TC-052 – TC-054, TC-056, TC-095 – TC-104 | manual device checklist |
| — | TC-108 | the Gradle build command |

`FakeNotificationSurface`: records `events` (`Foreground(notification, type)`, `Show(notification)`, `Stop`), exposes
`visible: Map<Int, ServiceNotification>` (ids shown and not removed by `stop`), `running: Boolean` (true after
`startForeground`, false after `stop`), `everStopped`, and `ids` (all ids seen). TC-072 asserts `visible.size <= 1`
after every event.

Notes for specific cases:

- TC-061 "type `location`": the last `Foreground` event's type. "Never stopped": no `Stop` event.
- TC-064: `FakeLocationSource.requests` counts high-accuracy, last known and network calls; one one-shot is three
  requests, so "one request in total" is asserted as `highAccuracyRequests == 1` and `requests` unchanged during the
  10 idle minutes.
- TC-074, TC-077, TC-085, TC-086: "0 source requests" is `requests == 0`.
- TC-078: the first core runs on a child scope `CoroutineScope(backgroundScope.coroutineContext + Job())`; dropping the
  process cancels that job; the restart builds a new core, `OneShot`, fake surface and fake source on the same folder.
- TC-080: asserts `AfterKill.RESTART` for each start kind.
- TC-063, TC-088: `File.setWritable(false)` on the folder; ineffective as root, CI runs as a normal user.
- TC-093: the checker entry point takes a `File`; the test passes a path that does not exist and asserts the
  `AssertionError` message contains it.

## Refactoring

- **Reason**: the service's behaviour (state, texts, permissions, restart) must be JVM-testable (FR-FGSERVICE-020);
  `LocationService` holds it today with `android.*` types.
- **Scope**: `LocationService.kt` moves its logic into `foreground/LocationServiceCore.kt` and its scope to the main
  dispatcher. `OneShot` is unchanged.
- **Risk**: medium. The adapter (rendering, foreground contract, background start rules) is not JVM-tested; the manual
  checklist (TC-095 – TC-104) covers it on the reference device.

## Manual follow-ups

1. Run the README checklist (TC-052 – TC-054, TC-056, TC-095 – TC-104) on the reference device before deployment; the
   factory has no device. This change touches an always-on location service: human review before merge (AGENTS.md,
   sensitive change).
2. Deployment and the agent (#3) apply the README permission commands after install, updates and reboots, and keep
   the app systemized.
3. If the sticky restart is refused on the reference device (TC-100), deployment adds
   `su -c cmd deviceidle whitelist +com.jorge.locator`; record it in the agent issue (#3), not in the locator.
