# Atalaya Locator

Kotlin Android application (package `com.jorge.locator`, minSdk 31, reference device Android 14).

This version shows only a read-only status screen: app name and version, the state of the precise location,
background location and notification permissions (`concedido` / `no concedido`), and "sin datos" for último fix,
último envío al server and conexión de comandos. It requests no permission and has no actions. Texts are always in
Spanish.

## Commands

From the repository root (no device or emulator needed):

```sh
apps/locator/gradlew -p apps/locator --offline assembleDebug lintDebug testDebugUnitTest
```

Each task also runs alone: `assembleDebug` (build the APK), `lintDebug` (Android lint), `testDebugUnitTest`
(JVM unit tests).

## Tests

JVM unit tests live in `app/src/test/`. They drive public behaviour through fakes (`Fakes.kt`): a fake permission
state, a fake location source and a fake clock. No test uses real time or waits.

## Manual checklist on the device

1. Open the app from the launcher: the status screen appears.
2. It shows "Atalaya Locator" and the same version that Android settings show for the app.
3. Each permission row shows "concedido" or "no concedido" as in Android settings; with approximate location only,
   "Ubicación precisa" shows "no concedido".
4. Grant or revoke a permission in Android settings, return to the app: the row shows the new state.
5. "Último fix", "Último envío al server" and "Conexión de comandos" show "sin datos".
6. There are no buttons and no permission dialog appears.
7. With the device language set to something other than Spanish, the screen is still in Spanish.
