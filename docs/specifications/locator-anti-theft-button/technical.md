# Technical specification: locator anti-theft button

Functional specification: `functional.md` (this folder). Wire contract: `contract.md` (this folder). Origin: issue #150
(part of #122). Test cases: `docs/changes/2026-12-26-2331-issue-150-122-desactivar-el-modo-antirrobo-con-un/testcases.md`
(TC-017 to TC-036). Sensitive change (SOS-adjacent): human review required. ADR 0003 applies (device identity by client
certificate through the shared mutual-TLS client).

Prerequisite: #145 (anti-theft cycle and `GET /anti-theft-status/{device}`) is on `main` (`server/src/anti_theft.rs`). The
server side of this change (the `activate` route) is in `../anti-theft-mode/technical.md` (TS-ANTITHEFT-017 to 021); the
locator depends only on `contract.md`. No new dependency (OkHttp and kotlinx-serialization are used already).

## Tiers

| Tier | Change |
| --- | --- |
| Locator presentation (`status`) | New section «Modo antirrobo» built from an anti-theft view; the only action of the screen. |
| Locator logic (new package `antitheft`) | State holder with one request at a time; HTTP client for the two calls. |
| Locator UI (`StatusActivity`) | Renders the section and one `Button`; forwards the tap. |
| Locator persistence, queue, manifest | Not affected: nothing is stored, nothing enters the offline queue, no permission. |
| Server | Out of this document: see the server technical specification. |
| Agent | Not affected. |

## Technical requirements

| ID | FR | Requirement |
| --- | --- | --- |
| TS-LOCANTITHEFT-001 | 001, 002 | `StatusContent` gains `antiTheft: AntiTheftView` (default value `AntiTheftView.Consulting`, so existing callers and tests compile). `AntiTheftView` is a sealed type in `status/AntiTheftPresenter.kt` with: `Consulting`, `Active(endsAtMs)`, `Inactive(failed: Boolean)`, `QueryFailed`, `Activating`. `presentAntiTheft(view, zone): AntiTheftSection(title = "Modo antirrobo", line, notice: String?, button: AntiTheftButton?)` with `AntiTheftButton` = `ACTIVATE` or `RETRY`. All texts are `const val` (Spanish, no locale-dependent call), exactly: `Modo antirrobo: consultando…`, `Modo antirrobo: activo hasta HH:MM`, `Modo antirrobo: inactivo`, `Modo antirrobo: no se pudo consultar`, `Modo antirrobo: activando…`, notice `No se pudo activar el modo antirrobo`, buttons `Activar modo antirrobo`, `Reintentar`. The section is the only place with a button; `StatusSection`/`StatusRow` stay text-only (FR-LOCSTATUS-007 holds for them). |
| TS-LOCANTITHEFT-002 | 003, 004, 005, 006, 011 | `antitheft/AntiTheft.kt`: `class AntiTheft(network: AntiTheftNetwork, scope: CoroutineScope, onChange: () -> Unit)` with `val view: AntiTheftView`, `fun refresh()` (on open and on return to foreground), `fun activate()`. `AntiTheftNetwork` is `suspend fun status(): AntiTheftReply` and `suspend fun activate(): AntiTheftReply`; `AntiTheftReply` is `Active(endsAtMs: Long)`, `Inactive` or `Failed`. `view` is set only from a reply: `Consulting` before the first reply, `Active`/`Inactive` from a reply, `QueryFailed` on a failed query, `Inactive(failed = true)` on a failed activation. After a failed re-query the previous `Active` is replaced by `QueryFailed` (TC-031). |
| TS-LOCANTITHEFT-003 | 007, 009 | One request at a time: a private `busy` flag set on the main thread when a request starts and cleared when its reply is applied. `refresh()` and `activate()` do nothing while `busy` (a foreground return during an activation starts nothing). `activate()` also does nothing unless `view` is `Inactive`, so no tap sends in `Consulting`, `Activating`, `Active` or `QueryFailed`. A tap sends at once: no dialog, no delay, no credential. `refresh()` sets `Consulting` and `activate()` sets `Activating` before launching the coroutine on `scope`, then calls `onChange`. The coroutine switches to the main dispatcher to apply the reply and call `onChange`. |
| TS-LOCANTITHEFT-004 | 010 | A failed activation is shown once (`Inactive(failed = true)`) and nothing else is kept: no retry loop, no persistence, no queue entry, no connectivity callback. The next tap or the next `refresh()` is the only way to send again. `Inactive(failed = true)` resets to `Inactive(failed = false)` when a new request starts. |
| TS-LOCANTITHEFT-005 | 004 | The `Active` line's time is `Instant.ofEpochMilli(endsAtMs)` at the injected `zone()`, formatted with `DateTimeFormatter.ofPattern("HH:mm", Locale.ROOT)` (24 hours, no date, independent of the device 12/24-hour setting). The zone is the same injected `() -> ZoneId` that `StatusScreen` already has. |
| TS-LOCANTITHEFT-006 | 003, 006, 012, 015 | `antitheft/AntiTheftHttp.kt`: `class AntiTheftHttp(http: OkHttpClient, timeoutMs: Long = 15_000)` with blocking `fun status(api: HttpUrl, deviceId: String): AntiTheftReply` and `fun activate(api, deviceId): AntiTheftReply`, built as `LockSchedulesHttp`/`ContactsHttp`: path segments `anti-theft-status` / `{device}` (/ `activate`), `GET` and `POST` with an empty body, `http.newBuilder().callTimeout(timeoutMs, MILLISECONDS)` per call. Success is `200` (status) or `200`/`201` (activate) with a body parsed by kotlinx-serialization into `{active: Boolean, ends_at: Long?}` (unknown keys ignored) that is consistent (`active` true needs `ends_at`, false needs `null`); everything else, including `IOException` and `SerializationException`, is `Failed`. The class has no `deactivate`/`renew` member and no `DELETE`/`PUT` code. It writes no log: no `Log` call, no `println`, no exception message with the URL or body. |
| TS-LOCANTITHEFT-007 | 003, 007, 012 | `LocatorApplication` builds one `AntiTheftHttp(http)` from the shared `mutualTlsHttp` client and exposes `antiTheftNetwork`: `withContext(Dispatchers.IO)`, reads `enrolment.sendingApi()` and `deviceId()`; `Failed` when either is null (no enrolment, no network call). |
| TS-LOCANTITHEFT-008 | 001, 003, 007 | `StatusActivity`: `onCreate` builds `AntiTheft(app.antiTheftNetwork, CoroutineScope(SupervisorJob() + Dispatchers.Main), ::render)`; `onResume` calls `antiTheft.refresh()` after `screen.returnedToForeground()` (on first open `onCreate` and `onResume` would both fire: `onCreate` does not call `refresh()`, only `onResume` does, so one query per open); `onDestroy` cancels the scope. `render()` adds the section: a title (bold), the line, the notice if any, and a `Button` only when `button != null` with `isEnabled = true`; the button's click calls `antiTheft.activate()` for `ACTIVATE` and `antiTheft.refresh()` for `RETRY`. No other `Button`, `Intent` or click handler is added; the existing `TextView`s keep `isClickable = false`. The class comment is updated (no longer "No actions"). |
| TS-LOCANTITHEFT-009 | 001, 003 | `StatusScreen` takes the anti-theft view as a lambda `antiTheft: () -> AntiTheftView = { AntiTheftView.Consulting }` and puts `presentAntiTheft(...)`'s section in `StatusContent.antiTheft`. It does not own the requests, so its snapshot rule (FR-LOCSTATUS-008) is unchanged. |
| TS-LOCANTITHEFT-010 | 013 | JVM tests drive `AntiTheft` with `AntiTheftHttp` against `MockWebServer`, an `UnconfinedTestDispatcher`/`runTest` scope and a fixed `() -> ZoneId`; the fake clock needs no time: `AntiTheft` reads no clock and starts no timer (TC-034). Request timeout cases pass a short `timeoutMs` and a `NO_RESPONSE` socket policy (the 15 s default is not waited). The fake logger of TC-032 is a recorder substituted where logging could happen; since the code never logs, the test also greps the source of the `antitheft` package for `Log.`/`println`. |
| TS-LOCANTITHEFT-011 | 014 | `apps/locator/README.md`: add the manual checklist steps of FR-LOCANTITHEFT-014 to the status-screen checklist, and update the line that says the screen has no buttons to «ningún botón salvo el del modo antirrobo». |

## Interfaces

```kotlin
// antitheft/AntiTheftReply.kt
sealed interface AntiTheftReply {
    data class Active(val endsAtMs: Long) : AntiTheftReply
    data object Inactive : AntiTheftReply
    data object Failed : AntiTheftReply
}
interface AntiTheftNetwork { suspend fun status(): AntiTheftReply; suspend fun activate(): AntiTheftReply }

// status/AntiTheftPresenter.kt
sealed interface AntiTheftView {
    data object Consulting : AntiTheftView
    data class Active(val endsAtMs: Long) : AntiTheftView
    data class Inactive(val failed: Boolean = false) : AntiTheftView
    data object QueryFailed : AntiTheftView
    data object Activating : AntiTheftView
}
enum class AntiTheftButton { ACTIVATE, RETRY }
data class AntiTheftSection(val title: String, val line: String, val notice: String?, val button: AntiTheftButton?)
fun presentAntiTheft(view: AntiTheftView, zone: ZoneId): AntiTheftSection
```

(`AntiTheftView.Active` carries the instant and `presentAntiTheft` formats it, so the zone is applied at presentation.)

Presentation table (button text shown only for the listed button):

| View | Line | Notice | Button |
| --- | --- | --- | --- |
| `Consulting` | `Modo antirrobo: consultando…` | none | none |
| `Active(t)` | `Modo antirrobo: activo hasta HH:MM` | none | none |
| `Inactive(false)` | `Modo antirrobo: inactivo` | none | `ACTIVATE` |
| `Inactive(true)` | `Modo antirrobo: inactivo` | `No se pudo activar el modo antirrobo` | `ACTIVATE` |
| `QueryFailed` | `Modo antirrobo: no se pudo consultar` | none | `RETRY` |
| `Activating` | `Modo antirrobo: activando…` | none | none |

## Concurrency

`AntiTheft` state is touched only on the main thread; network calls run on `Dispatchers.IO` inside `AntiTheftNetwork`.
`busy` makes the section single-flight. If the activity is destroyed during a request, the scope is cancelled and the
reply is dropped (the server may already have activated; the next open queries the real state, FR-LOCANTITHEFT-011).

## Errors and privacy

Every failure maps to `Failed`; the screen shows the fixed texts above, never a cause. Nothing about the request, reply,
`ends_at`, id or fingerprint is logged (FR-LOCANTITHEFT-012). Nothing is persisted, so a killed process leaves nothing
pending (FR-LOCANTITHEFT-010).

## Compatibility

Only additions: `StatusContent` gets a defaulted field and `StatusScreen` a defaulted parameter, so existing tests compile.
Existing status tests that compare a whole `StatusContent` need the default `antiTheft` value, which is
`presentAntiTheft(Consulting, zone)`; the tests stage updates those that build an expected `StatusContent` by hand.

## Files to change

All under `apps/locator/` (`app/src/main/java/com/jorge/locator/` abbreviated `…/`).

| File | Change |
| --- | --- |
| `…/antitheft/AntiTheftReply.kt` | New: `AntiTheftReply`, `AntiTheftNetwork`. |
| `…/antitheft/AntiTheftHttp.kt` | New: TS-LOCANTITHEFT-006. |
| `…/antitheft/AntiTheft.kt` | New: state holder, TS-LOCANTITHEFT-002 to 004. |
| `…/status/AntiTheftPresenter.kt` | New: view, section, texts, TS-LOCANTITHEFT-001, 005. |
| `…/status/StatusPresenter.kt` | `StatusContent.antiTheft`, `presentStatus` takes the view. |
| `…/status/StatusScreen.kt` | `antiTheft` lambda, TS-LOCANTITHEFT-009. |
| `…/StatusActivity.kt` | Section and button, lifecycle, TS-LOCANTITHEFT-008. |
| `…/LocatorApplication.kt` | `antiTheftNetwork`, TS-LOCANTITHEFT-007. |
| `apps/locator/README.md` | TS-LOCANTITHEFT-011. |

## Test files

All under `apps/locator/app/src/test/java/com/jorge/locator/antitheft/` (JUnit 4, `MockWebServer`, `runTest`) unless noted.

| File | Test cases |
| --- | --- |
| `AntiTheftPresentationTest.kt` | TC-017, TC-018, TC-022 (presenter, no network) |
| `AntiTheftQueryTest.kt` | TC-019, TC-020, TC-021, TC-023, TC-024, TC-025, TC-031, TC-034 |
| `AntiTheftActivateTest.kt` | TC-026, TC-027, TC-028, TC-029, TC-030 |
| `AntiTheftWireTest.kt` | TC-032, TC-033 (requests recorded, identity client, log scan, only `GET`/`activate`) |
| `AntiTheftHarness.kt` | Shared fixture: `MockWebServer`, `AntiTheft`, zone UTC+2, helper to render the section |
| `AntiTheftDocsTest.kt` | TC-035 (reads `apps/locator/README.md`) |
| (build) | TC-036, the Gradle command |

`ends_at` in the test cases is written as an ISO instant for readability; on the wire it is milliseconds
(`2030-01-01T12:05:00Z` is `1893499500000`), as in `contract.md`. Existing `status/StatusPresenterTest.kt` and
`StatusScreenTest.kt` stay green through the defaults (TC-017's last clause).

## Refactoring

None beyond the defaulted additions above.

## Manual follow-ups

1. The manual checklist of `apps/locator/README.md` runs on the reference device before deployment; the factory has no
   device, so the tap, the real mutual-TLS call and the panel history are checked by a human.
2. Human review (SOS-adjacent): the single-tap activation without confirmation, and the absence of any deactivate or renew
   request in the locator.
