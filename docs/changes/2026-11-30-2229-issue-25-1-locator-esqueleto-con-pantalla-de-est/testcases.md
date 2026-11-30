# Test cases: issue #25, locator status screen

Specification: `docs/specifications/locator-status-screen/functional.md`. Use cases: UC-LOCSTATUS-001, UC-LOCSTATUS-002.

## Levels and boundaries

- **Unit (JVM)**: `apps/locator/app/src/test/`, run by `testDebugUnitTest`, without device or emulator. The app has no
  Robolectric, so JVM tests exercise the status screen's presentation (what the screen shows as text) and the
  reading-to-fix conversion through their public Kotlin interfaces, never an `Activity`.
- **Boundaries faked in JVM tests** (and only these): the Android permission state (a fake that answers, per Android
  permission name, granted or not: `ACCESS_FINE_LOCATION`, `ACCESS_COARSE_LOCATION`, `ACCESS_BACKGROUND_LOCATION`,
  `POST_NOTIFICATIONS`), the app info (name and version as Android reports them), the location source and the clock.
- **End-to-end (manual, on the device)**: the launcher entry, the real `Activity` lifecycle, Android settings and the
  device language cannot be driven from the JVM. These cases are the manual checklist of `apps/locator/README.md`;
  the verify stage has no surface for them (see `no-feature-path.md`).
- **Documentation check**: README content, checked by reading `apps/locator/README.md` at review.

Fake values used below: version "0.1.0"; coordinates `lat` 1.234567, `lon` 2.345678 (and negatives -1.5, -2.5);
clock fixed at 1000000000000 ms (2001-09-09T01:46:40Z), far from any real "now".

Rows of the screen are written as `<label>: <value>`, as in the spec flows. Labels: "Ubicación precisa",
"Ubicación en segundo plano", "Notificaciones", "Último fix", "Último envío al server", "Conexión de comandos".

## Status screen presentation (unit, JVM)

| ID | FR | UC | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|
| TC-001 | FR-LOCSTATUS-003, FR-LOCSTATUS-009 | UC-LOCSTATUS-001 | App info reports name "Atalaya Locator", version "0.1.0" | The screen content is presented | It contains the text "Atalaya Locator" and the text "0.1.0" | Version comes from the app info fake, not a literal in the presenter: a second run with version "9.9.9" shows "9.9.9" |
| TC-002 | FR-LOCSTATUS-004, FR-LOCSTATUS-005, FR-LOCSTATUS-009 | UC-LOCSTATUS-001 (main flow) | Fake permissions: fine and coarse location granted, background not granted, notifications granted | The screen content is presented | Exactly these three permission rows: "Ubicación precisa: concedido", "Ubicación en segundo plano: no concedido", "Notificaciones: concedido" | Mixed state; each permission is independent of the others |
| TC-003 | FR-LOCSTATUS-005, FR-LOCSTATUS-009 | UC-LOCSTATUS-001 A1 | Fake permissions: none granted (fresh install) | The screen content is presented | "Ubicación precisa: no concedido", "Ubicación en segundo plano: no concedido", "Notificaciones: no concedido" | Empty state: nothing granted |
| TC-004 | FR-LOCSTATUS-005, FR-LOCSTATUS-009 | — | Fake permissions: all four granted | The screen content is presented | "Ubicación precisa: concedido", "Ubicación en segundo plano: concedido", "Notificaciones: concedido" | Full state |
| TC-005 | FR-LOCSTATUS-005 | UC-LOCSTATUS-001 A2 | Fake permissions: coarse location granted, fine location not granted; others not granted | The screen content is presented | "Ubicación precisa: no concedido" | Approximate-only location must not count as precise |
| TC-006 | FR-LOCSTATUS-006, FR-LOCSTATUS-009 | UC-LOCSTATUS-001 | Any permission state (run with all granted and with none granted) | The screen content is presented | "Último fix: sin datos", "Último envío al server: sin datos", "Conexión de comandos: sin datos", under the sections "Alta" / "Conexión" | Placeholders do not depend on permissions |
| TC-007 | FR-LOCSTATUS-002 | UC-LOCSTATUS-001 | JVM default locale set to English (`Locale.ENGLISH`), then to French; permissions as in TC-002 | The screen content is presented | The same Spanish texts as TC-002 and TC-006 ("concedido", "no concedido", "sin datos", Spanish labels); no "granted", "denied" or "no data" | Device language other than Spanish; locale restored after the test |
| TC-008 | FR-LOCSTATUS-007 | UC-LOCSTATUS-001 A4 | Permissions as in TC-003 | The screen content is presented | The content is only the name, the version and the six `label: value` rows of TC-003/TC-006; it has no actions (no element a user can activate) | No permission granted must not turn into a "grant" action |

## Refresh on open and on return to foreground (unit, JVM)

The screen's state holder is driven through its public "shown" / "returned to foreground" entry points with the
fake permission state; no Android lifecycle is involved.

| ID | FR | UC | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|
| TC-009 | FR-LOCSTATUS-008 | UC-LOCSTATUS-001 A3 | Screen shown with background location not granted ("Ubicación en segundo plano: no concedido"); the fake then reports it granted | The screen returns to the foreground | "Ubicación en segundo plano: concedido" | Grant while away |
| TC-010 | FR-LOCSTATUS-008 | UC-LOCSTATUS-001 A3 | Screen shown with notifications granted; the fake then reports them not granted | The screen returns to the foreground | "Notificaciones: no concedido" | Revocation while away |
| TC-011 | FR-LOCSTATUS-008 | UC-LOCSTATUS-001 step 4 | Screen shown with background location not granted; the fake then reports it granted | Nothing happens (no return to foreground) | The content still shows "Ubicación en segundo plano: no concedido" | No live update while in the foreground |
| TC-012 | FR-LOCSTATUS-008 | UC-LOCSTATUS-001 | Screen shown with permissions as in TC-002; the fake does not change | The screen returns to the foreground three times | The content equals TC-002's rows each time | Repeated action is idempotent |

## Reading to fix (unit, JVM)

| ID | FR | UC | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|
| TC-013 | FR-LOCSTATUS-012, FR-LOCSTATUS-013 | UC-LOCSTATUS-002 step 3 | Simulated location source returns `lat` 1.234567, `lon` 2.345678, `acc` 12.5, `prov` "gps"; injected clock fixed at 1000000000000 ms | The locator produces a fix from the source | Fix has `lat` 1.234567, `lon` 2.345678, `acc` 12.5, `prov` "gps", `ts` 1000000000000; the test finishes without sleeping or waiting for real time | Clock value far from real now proves the real clock is not used |
| TC-014 | FR-LOCSTATUS-012 | UC-LOCSTATUS-002 A1 | Simulated reading carries its own time 1500000000000 ms; clock fixed at 1000000000000 ms | A fix is produced | `ts` is 1000000000000, not 1500000000000 | Reading time differs from clock time |
| TC-015 | FR-LOCSTATUS-012 | UC-LOCSTATUS-002 | Simulated reading `lat` -1.5, `lon` -2.5, `acc` 0.0, `prov` "network"; clock at 1000000000000 ms | A fix is produced | `lat` -1.5, `lon` -2.5, `acc` 0.0, `prov` "network" | Negative coordinates, zero accuracy and a non-GPS provider pass through unchanged (no rounding, no abs, no provider rewrite) |
| TC-016 | FR-LOCSTATUS-012, FR-LOCSTATUS-013 | UC-LOCSTATUS-002 step 4 | Clock fixed at 1000000000000 ms, then set (not waited) to 1000000005000 ms | Two fixes are produced, one at each clock value | First `ts` 1000000000000, second `ts` 1000000005000 | Repeated action follows the clock without real waiting |

## End-to-end on the device (manual checklist)

| ID | FR | UC | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|
| TC-017 | FR-LOCSTATUS-001, FR-LOCSTATUS-003 | UC-LOCSTATUS-001 | Locator 0.1.0 installed on the reference device (Android 14) | The person taps the locator icon in the launcher | The status screen opens showing "Atalaya Locator" and "0.1.0", the same version Android settings show for the app | — |
| TC-018 | FR-LOCSTATUS-002, FR-LOCSTATUS-004, FR-LOCSTATUS-005, FR-LOCSTATUS-006 | UC-LOCSTATUS-001 | Device language English; fine location and notifications granted, background not | The locator is opened | Spanish texts: "Ubicación precisa: concedido", "Ubicación en segundo plano: no concedido", "Notificaciones: concedido", and "sin datos" for último fix, último envío al server and conexión de comandos | Non-Spanish device language |
| TC-019 | FR-LOCSTATUS-007 | UC-LOCSTATUS-001 A1, A4 | Fresh install, no permission granted | The locator is opened | All three permissions show "no concedido"; no permission dialog appears; the screen has no buttons; no device setting changed | Empty state |
| TC-020 | FR-LOCSTATUS-008 | UC-LOCSTATUS-001 A3 | Status screen open with background location "no concedido" | The person grants background location in Android settings and returns to the locator; then revokes notifications and returns again | First return shows "Ubicación en segundo plano: concedido"; second shows "Notificaciones: no concedido" | Grant and revoke |
| TC-021 | FR-LOCSTATUS-005 | UC-LOCSTATUS-001 A2 | Location granted as approximate only | The locator is opened | "Ubicación precisa: no concedido" | Approximate-only |

## Documentation and build (documentation check, build)

| ID | FR | UC | Given | When | Then | Corner cases |
|---|---|---|---|---|---|---|
| TC-022 | FR-LOCSTATUS-010 | UC-LOCSTATUS-002 steps 1–2 | `apps/locator/README.md` on the branch | A developer reads it and runs its commands | It names Gradle commands for build, lint and JVM tests (`assembleDebug`, `lintDebug`, `testDebugUnitTest`), and running them passes | — |
| TC-023 | FR-LOCSTATUS-011 | UC-LOCSTATUS-002 step 5 | `apps/locator/README.md` on the branch | A developer reads the manual checklist | It contains at least: open from launcher and see the status screen; see name and version; see each permission as "concedido" / "no concedido"; change a permission in settings, return and see the new state; see "sin datos" for último fix, último envío and conexión de comandos | — |
| TC-024 | FR-LOCSTATUS-009, FR-LOCSTATUS-013 | UC-LOCSTATUS-002 step 3, E1 | The branch, no device or emulator attached | `apps/locator/gradlew -p apps/locator --offline assembleDebug lintDebug testDebugUnitTest` runs | It succeeds, and the test report includes TC-001–TC-016; tests and README contain only the fake values listed above (no real coordinates, fingerprints, hostnames or credentials) | No device |

## Coverage

| FR | Cases |
|---|---|
| FR-LOCSTATUS-001 | TC-017 |
| FR-LOCSTATUS-002 | TC-007, TC-018 |
| FR-LOCSTATUS-003 | TC-001, TC-017 |
| FR-LOCSTATUS-004 | TC-002, TC-018 |
| FR-LOCSTATUS-005 | TC-002, TC-003, TC-004, TC-005, TC-018, TC-021 |
| FR-LOCSTATUS-006 | TC-006, TC-018 |
| FR-LOCSTATUS-007 | TC-008, TC-019 |
| FR-LOCSTATUS-008 | TC-009, TC-010, TC-011, TC-012, TC-020 |
| FR-LOCSTATUS-009 | TC-001, TC-002, TC-003, TC-004, TC-006, TC-024 |
| FR-LOCSTATUS-010 | TC-022 |
| FR-LOCSTATUS-011 | TC-023 |
| FR-LOCSTATUS-012 | TC-013, TC-014, TC-015, TC-016 |
| FR-LOCSTATUS-013 | TC-013, TC-016, TC-024 |

Flows: UC-LOCSTATUS-001 is covered end to end by TC-017–TC-021 (manual) and at the lowest JVM level by TC-001–TC-012;
UC-LOCSTATUS-002 by TC-022–TC-024 and TC-013–TC-016.
