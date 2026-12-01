# Atalaya Locator

Kotlin Android application (package `com.jorge.locator`, minSdk 31, reference device Android 14).

This version shows only a read-only status screen: app name and version, the state of the precise location,
background location and notification permissions (`concedido` / `no concedido`), and "sin datos" for último fix,
último envío al server and conexión de comandos. It requests no permission and has no actions. Texts are always in
Spanish.

## One-shot fix

From a root shell, start one location attempt:

```sh
su -c am start-foreground-service -n com.jorge.locator/.LocationService
```

The service shows a notification while it runs and removes it when done. The one-shot has a 30 s time limit and tries,
in order: a high-accuracy position; if there is none in time, the last known position if it is at most 2 minutes old;
else the network (WiFi/cell) location; else a report without location. The report holds at most one fix and a sample
(battery level and charging, network type and signal; never a WiFi name). It uses Google Play services when
available, else the platform location API. A second start while a one-shot runs joins it.

The result is written to `/data/data/com.jorge.locator/files/last.json` (app-private, readable with root), replaced
atomically on each one-shot. With a fix (fake values):

```json
{ "lat": 40.0, "lon": -3.0, "acc": 12.5, "ts": 1700000000000, "prov": "gps" }
```

`ts` is the reading time (Unix ms); `prov` is `gps`, `fused` or `network`. Without location:

```json
{ "error": "no_fix" }
```

A position while the app is in the background needs location allowed "all the time"; otherwise the result is
`no_fix`.

## Commands

From the repository root (no device or emulator needed):

```sh
apps/locator/gradlew -p apps/locator --offline assembleDebug lintDebug testDebugUnitTest
```

Each task also runs alone: `assembleDebug` (build the APK), `lintDebug` (Android lint), `testDebugUnitTest`
(JVM unit tests).

## Tests

JVM unit tests live in `app/src/test/`. They drive public behaviour through fakes (`Fakes.kt`): a fake permission
state, a fake location source (high-accuracy, last known and network operations), fake battery/network state, a
fixed clock and a virtual-time clock. The last-fix cache is tested on a real temporary directory. No test uses real
time or waits.

## Manual checklist on the device

1. Open the app from the launcher: the status screen appears.
2. It shows "Atalaya Locator" and the same version that Android settings show for the app.
3. Each permission row shows "concedido" or "no concedido" as in Android settings; with approximate location only,
   "Ubicación precisa" shows "no concedido".
4. Grant or revoke a permission in Android settings, return to the app: the row shows the new state.
5. "Último fix", "Último envío al server" and "Conexión de comandos" show "sin datos".
6. There are no buttons and no permission dialog appears.
7. With the device language set to something other than Spanish, the screen is still in Spanish.

One-shot fix (location allowed "all the time"):

8. Outdoors, run `su -c am start-foreground-service -n com.jorge.locator/.LocationService`: the notification
   "Obteniendo la ubicación" appears and disappears within 30 s. `su -c cat
   /data/data/com.jorge.locator/files/last.json` shows the five fields with a recent `ts`.
9. Move indoors without GPS signal and start it again: within 30 s `last.json` has `prov` `network`, or the earlier fix
   (same `ts`) if it is at most 2 minutes old.
10. Switch device location off and start it again, timing it: the notification disappears within 30 s, `last.json`
    is exactly `{"error":"no_fix"}`, and no other notification or dialog appears.
11. Disable Play services (`su -c pm disable-user --user 0 com.google.android.gms`) and repeat step 8: same result,
    `prov` `gps` or `network`. Re-enable with `su -c pm enable com.google.android.gms`.
12. Run the start command twice within 2 s: one notification only, gone within 30 s of the first start; `last.json`
    holds one fix.
13. `cat /data/data/com.jorge.locator/files/last.json` without `su` fails with "Permission denied"; `su -c ls -l` on it
    shows the app user as owner and no permission for others.
