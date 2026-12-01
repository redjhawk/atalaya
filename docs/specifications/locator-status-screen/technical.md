# Technical specification: locator status screen

Functional specification: `functional.md` (this folder). Origin: issue #25 (parent #1). Use cases:
`docs/use-cases/locator-status-screen/`. Test cases:
`docs/changes/2026-11-30-2229-issue-25-1-locator-esqueleto-con-pantalla-de-est/testcases.md` (TC-001 to TC-024).

## Prerequisites

None. The Gradle project, the placeholder `StatusActivity`, the version catalog and the locator CI workflow
(`.github/workflows/locator.yml`, from #61) are already on `main`.

## Tiers

| Tier | Change |
| --- | --- |
| Locator UI (`StatusActivity`) | Replaces the placeholder with the status screen, built in code from a presentation model. |
| Locator presentation (`status` package) | New: permission state, app info, the content model and its presenter, the state holder that re-reads on open and on return to foreground. |
| Locator location (`location` package) | New: location source, reading, clock, fix, and the conversion from reading to fix. No real location source yet (#26). |
| Locator manifest | Declares the four permissions the screen reports, so they can be granted in Android settings. Nothing requests them. |
| Locator persistence | Not affected: nothing is stored. |
| Locator network | Not affected: no telemetry, no command connection. |
| Server, agent | Not affected: the issue is `[#1]`, locator only. |
| CI | Not affected: #61's workflow already runs `assembleDebug lintDebug testDebugUnitTest` on PRs that touch `apps/locator/`. |

No new dependency. JVM tests use JUnit 4 and `kotlinx-coroutines-test`, already in `libs.versions.toml`.

## Technical requirements

| ID | FR | Requirement |
| --- | --- | --- |
| TS-LOCSTATUS-001 | FR-LOCSTATUS-001 | `StatusActivity` stays the only activity and the `MAIN`/`LAUNCHER` entry of the manifest. |
| TS-LOCSTATUS-002 | FR-LOCSTATUS-002 | Every text of the screen except the app name is a Kotlin `const val` in `StatusPresenter.kt`. No locale-dependent call (`String.format`, `lowercase()`, resources with translations) builds them, so the device language cannot change them. The app name comes from the manifest label `@string/app_name`, which has only the default `values/` entry. |
| TS-LOCSTATUS-003 | FR-LOCSTATUS-003 | `AppInfo(name, version)` is read from Android once, in `onCreate`: `name` = `applicationInfo.loadLabel(packageManager).toString()`, `version` = the installed package's `versionName` (`""` if null). The presenter shows `name` and `"Versión " + version`; no version literal in code. |
| TS-LOCSTATUS-004 | FR-LOCSTATUS-004, FR-LOCSTATUS-005 | `presentStatus` maps each row to one Android permission: "Ubicación precisa" ← `ACCESS_FINE_LOCATION`; "Ubicación en segundo plano" ← `ACCESS_BACKGROUND_LOCATION`; "Notificaciones" ← `POST_NOTIFICATIONS`. `ACCESS_COARSE_LOCATION` is never consulted, so approximate-only shows "no concedido". Value is exactly `concedido` or `no concedido`. |
| TS-LOCSTATUS-005 | FR-LOCSTATUS-005 | `AndroidPermissionState.isGranted(p)` = `context.checkSelfPermission(p) == PERMISSION_GRANTED`, except `POST_NOTIFICATIONS` below API 33 (where it is not a runtime permission): `NotificationManagerCompat.from(context).areNotificationsEnabled()`. |
| TS-LOCSTATUS-006 | FR-LOCSTATUS-006 | Changed by #27. Section "Alta y conexión" holds, in order, "Último fix" (`sin datos`), "Último envío al server" (last confirmed batch as `dd/MM/yyyy HH:mm` in the device zone, or `sin datos`), "Conexión de comandos" (`sin datos`) and "Elementos en cola" (count), independent of permissions. `presentStatus` and `StatusScreen` take a `QueueStatus` and a zone: see `../locator-offline-queue/technical.md` (TS-OFFQUEUE-018). |
| TS-LOCSTATUS-007 | FR-LOCSTATUS-007 | The content model has no action type. The activity renders only non-clickable, non-focusable `TextView`s inside a `ScrollView`; it never calls `requestPermissions`, never starts an `Intent`, never writes a setting. |
| TS-LOCSTATUS-008 | FR-LOCSTATUS-008 | `StatusScreen` reads permissions and presents a new snapshot only in `shown()` and `returnedToForeground()`. `content` is the last snapshot; nothing else updates it. The activity calls `shown()` in `onCreate` and `returnedToForeground()` in `onResume`, then renders. |
| TS-LOCSTATUS-009 | FR-LOCSTATUS-009 | `presentStatus` and `StatusScreen` are plain Kotlin with no `android.*` type in their signatures, so JVM tests drive them with a fake `PermissionState` and literal `AppInfo`. |
| TS-LOCSTATUS-010 | FR-LOCSTATUS-012 | Changed by #26. `Reading.toFix(prov = this.prov)` returns `Fix(lat, lon, acc, ts = timeMs, prov)` with every value copied unchanged; `Reading.timeMs` is required. The clock is never used for a fix `ts`. Applies to every source (high-accuracy, last known, network): see `../locator-one-shot/technical.md` (TS-ONESHOT-004). `Locator` is removed. |
| TS-LOCSTATUS-011 | FR-LOCSTATUS-013 | Changed by #26. Tested through `OneShot.request()` with a fake source answering at once and a `FakeClock` fixed at a time different from the reading time; no `System.currentTimeMillis` or `Thread.sleep`. |
| TS-LOCSTATUS-012 | FR-LOCSTATUS-010, FR-LOCSTATUS-011 | `apps/locator/README.md` is rewritten: commands, where tests live and what they fake, the manual checklist. |

## Components

All under `apps/locator/app/src/main/java/com/jorge/locator/`.

### `location/` (new)

As built by #25. #26 replaces `LocationSource.read()`, makes `Reading.timeMs` the fix `ts` and removes `Locator`; the
current shape is in `../locator-one-shot/technical.md`.

```kotlin
// LocationSource.kt
data class Reading(val lat: Double, val lon: Double, val acc: Double, val prov: String, val timeMs: Long? = null)
interface LocationSource { suspend fun read(): Reading }

// Clock.kt
fun interface Clock { fun nowMs(): Long }          // Unix epoch milliseconds
object WallClock : Clock { override fun nowMs() = System.currentTimeMillis() }

// Fix.kt
data class Fix(val lat: Double, val lon: Double, val acc: Double, val ts: Long, val prov: String)

// Locator.kt
class Locator(private val source: LocationSource, private val clock: Clock) {
    suspend fun fix(): Fix
}
```

- `Reading.timeMs` is the time the source attaches to its reading (Android's `Location.time`); it exists so
  TC-014 can prove the fix ignores it.
- `read()` is `suspend` because real sources (#26) answer asynchronously; `fun interface` cannot hold a
  `suspend` member, so `LocationSource` is a plain interface.
- `Fix` uses the field names and types of the batch (`ts` Unix ms, `acc` metres). No serialization annotation
  yet: nothing sends a fix in this issue.
- Nothing in the app instantiates `Locator` in this issue; #26 wires a real source.

### `status/` (new)

```kotlin
// PermissionState.kt
interface PermissionState { fun isGranted(permission: String): Boolean }
class AndroidPermissionState(private val context: Context) : PermissionState   // TS-LOCSTATUS-005

// AppInfo.kt
data class AppInfo(val name: String, val version: String)
fun Context.readAppInfo(): AppInfo                                              // TS-LOCSTATUS-003

// StatusPresenter.kt
data class StatusContent(val appName: String, val versionText: String, val sections: List<StatusSection>)
data class StatusSection(val title: String, val rows: List<StatusRow>)
data class StatusRow(val label: String, val value: String) { val text: String get() = "$label: $value" }
fun presentStatus(app: AppInfo, permissions: PermissionState): StatusContent

// StatusScreen.kt
class StatusScreen(private val app: AppInfo, private val permissions: PermissionState) {
    var content: StatusContent? = null; private set
    fun shown()
    fun returnedToForeground()
}
```

`readAppInfo` uses `packageManager.getPackageInfo(packageName, PackageInfoFlags.of(0))` on API 33+ and the
deprecated `getPackageInfo(packageName, 0)` (with `@Suppress("DEPRECATION")`) below, so lint's `NewApi` passes
with minSdk 31.

Content produced by `presentStatus`, in order (texts are exact):

| Part | Text |
| --- | --- |
| `appName` | `app.name` |
| `versionText` | `Versión <app.version>` |
| Section 1 title | `Permisos` |
| rows | `Ubicación precisa`, `Ubicación en segundo plano`, `Notificaciones` → `concedido` / `no concedido` |
| Section 2 title | `Alta y conexión` |
| rows | `Último fix`, `Último envío al server`, `Conexión de comandos` → `sin datos` |

Since #27 the section has a fourth row, `Elementos en cola`, and `Último envío al server` shows the last confirmed
batch (TS-LOCSTATUS-006); TC-008's whole structure gains that row.

The single heading "Alta y conexión" is the "Alta / Conexión" section of TC-006. TC-008's "only name, version and
six rows" means: `StatusContent` equals exactly this structure (two section titles, six rows), compared whole.

### `StatusActivity.kt` (rewritten)

- `onCreate`: `screen = StatusScreen(readAppInfo(), AndroidPermissionState(this))`; build a `ScrollView` holding a
  vertical `LinearLayout` (padding 16 dp); `screen.shown()`; `render()`.
- `onResume`: `screen.returnedToForeground()`; `render()`. (On first open `onCreate` and `onResume` both read;
  reading is idempotent, TC-012.)
- `render()`: clears the layout and adds one `TextView` each for `appName` (larger text), `versionText`, every
  section title (bold) and every `row.text`. Texts come from the content, so no string literal or concatenation
  reaches `setText` (avoids lint `SetTextI18n`).
- No theme, layout XML or menu is added.

### `AndroidManifest.xml`

Adds `<uses-permission>` for `ACCESS_FINE_LOCATION`, `ACCESS_COARSE_LOCATION` (lint `CoarseFineLocation` requires
it with fine), `ACCESS_BACKGROUND_LOCATION` and `POST_NOTIFICATIONS`. Without these Android settings cannot grant
them and TC-018 – TC-021 cannot pass. Declaring is not requesting: FR-LOCSTATUS-007 holds.

### `apps/locator/README.md` (rewritten)

1. What the locator is and what this version does (status screen only).
2. Commands, from the repository root:
   `apps/locator/gradlew -p apps/locator --offline assembleDebug lintDebug testDebugUnitTest`, plus each task
   alone; tests need no device or emulator.
3. Where tests live (`app/src/test/`) and the pattern: fakes for permission state, location source and clock;
   no real time.
4. Manual checklist on the device (TC-017 – TC-021, TC-023): open from launcher and see the status screen; see
   "Atalaya Locator" and the version that Android settings show; see each permission as "concedido" /
   "no concedido" (including approximate-only → precise "no concedido"); grant or revoke a permission in settings,
   return and see the new state; see "sin datos" in último fix, último envío al server and conexión de comandos;
   no buttons and no permission dialog; device language other than Spanish still shows Spanish.

No real coordinates, hostnames, fingerprints or credentials.

## Validation and errors

No input from outside the app; no loading or error states. `versionName == null` (not possible with the Gradle
config) shows `Versión ` with an empty version rather than crashing. `StatusScreen.content` is `null` only before
`shown()`; the activity always calls `shown()` first.

## Concurrency

The screen runs on the main thread; `checkSelfPermission` and `getPackageInfo` are local and fast. No coroutine,
thread or listener is started by the screen. (The one-shot of #26 runs in `LocationService`, not in the screen.)

## Compatibility

- minSdk 31: `POST_NOTIFICATIONS` and the `PackageInfoFlags` overload handled per API level (above).
- Reference device Android 14 (API 34, `targetSdk` 34): every permission is read with `checkSelfPermission`.
- The manifest label and launcher entry are unchanged.

## Files to change

| File | Change |
| --- | --- |
| `apps/locator/app/src/main/java/com/jorge/locator/StatusActivity.kt` | Rewritten (status screen). |
| `apps/locator/app/src/main/java/com/jorge/locator/status/PermissionState.kt` | New. |
| `apps/locator/app/src/main/java/com/jorge/locator/status/AppInfo.kt` | New. |
| `apps/locator/app/src/main/java/com/jorge/locator/status/StatusPresenter.kt` | New. |
| `apps/locator/app/src/main/java/com/jorge/locator/status/StatusScreen.kt` | New. |
| `apps/locator/app/src/main/java/com/jorge/locator/location/LocationSource.kt` | New. |
| `apps/locator/app/src/main/java/com/jorge/locator/location/Clock.kt` | New. |
| `apps/locator/app/src/main/java/com/jorge/locator/location/Fix.kt` | New. |
| `apps/locator/app/src/main/java/com/jorge/locator/location/Locator.kt` | New. |
| `apps/locator/app/src/main/AndroidManifest.xml` | Four `<uses-permission>`. |
| `apps/locator/README.md` | Rewritten. |
| `apps/locator/app/src/test/java/com/jorge/locator/BuildSmokeTest.kt` | Deleted by the tests stage (`delete.txt`): its own comment says it lasts until #25's first behaviour test. |

`strings.xml`, `build.gradle.kts` and `libs.versions.toml` do not change.

## Test files

All under `apps/locator/app/src/test/java/com/jorge/locator/`. JUnit 4; `runTest` from `kotlinx-coroutines-test`
for `Locator.fix()`.

| File | Test cases | Level |
| --- | --- | --- |
| `status/StatusPresenterTest.kt` | TC-001 – TC-008 | unit (JVM), `presentStatus` |
| `status/StatusScreenTest.kt` | TC-009 – TC-012 | unit (JVM), `StatusScreen` |
| `location/OneShotTest.kt` | TC-013 – TC-016 (redefined by #26) | unit (JVM), `OneShot`; replaces #25's `location/LocatorTest.kt` |
| `Fakes.kt` | — | `FakePermissionState` (mutable set of granted permission names, using `android.Manifest.permission` constants, which compile to string constants), `FakeLocationSource` (returns a set `Reading`), `FakeClock` (mutable `nowMs`) |
| `apps/locator/README.md` | TC-022, TC-023 | documentation check at review |
| — | TC-024 | the build command itself |
| — | TC-017 – TC-021 | manual checklist on the device; no automated test |

Notes:

- TC-007 sets `Locale.setDefault(Locale.ENGLISH)` then `Locale.FRENCH`, restores the original in `@After`.
- TC-008 compares the whole `StatusContent` with the expected structure.
- TC-011 changes the fake after `shown()` and asserts `content` without calling either entry point.
- TC-013 – TC-016 use the fake values of the test cases only; `FakeClock` is set, never waited on.

## Refactoring

- **Reason**: the placeholder `StatusActivity` and `BuildSmokeTest` were scaffolding for this issue.
- **Scope**: replace both; nothing else.
- **Risk**: low; the launcher entry and app label stay.

## Manual follow-ups

1. Run the manual checklist of `apps/locator/README.md` on the reference device before deployment (TC-017 –
   TC-021); the factory has no device.
