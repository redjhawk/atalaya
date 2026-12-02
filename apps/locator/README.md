# Atalaya Locator

Kotlin Android application (package `com.jorge.locator`, minSdk 31, reference device Android 14).

The app runs an always-on location service besides a read-only status screen. The status screen shows the app name
and version, the state of the precise location, background location and notification permissions (`concedido` /
`no concedido`), the time of the last confirmed batch ("Último envío al server", `dd/MM/yyyy HH:mm` or "sin datos"),
the number of elements in the offline queue ("Elementos en cola"), and "sin datos" for último fix and conexión de
comandos. It requests no permission and has no actions. Texts are always in Spanish.

## Location service

The service is always on as a location foreground service with one silent notification: «Atalaya activo» while idle,
«Obteniendo la ubicación» during a one-shot. It has no buttons, no expanded text, no time and no position. When the
notification is swiped away it is shown again at once. The locator posts no other notification.

- It starts at boot (`BOOT_COMPLETED`) without opening the app, and restarts by itself after Android kills the process
  (sticky restart; a one-shot in flight is not resumed). Boot and restart never take a fix nor touch `last.json`.
- No command, intent action, extra or button stops it. Force-stop and uninstall are outside the locator (deployment
  and agent, #3).
- Without location permission, a start command shows «Obteniendo la ubicación» while the one-shot runs, writes
  `{"error":"no_fix"}` and the service stops; boot and restart show nothing and do not run.
- Without notifications permission (or with app notifications off, or the channel blocked), a start command asks for
  no location, writes `{"error":"no_fix"}` and the service stops; boot and restart do not run.

Start a fix from a root shell and read the result:

```sh
su -c am start-foreground-service -n com.jorge.locator/.LocationService
su -c cat /data/data/com.jorge.locator/files/last.json
```

The manifest declares exactly nine permissions: `ACCESS_FINE_LOCATION`, `ACCESS_COARSE_LOCATION`,
`ACCESS_BACKGROUND_LOCATION`, `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_LOCATION`, `INTERNET`, `ACCESS_NETWORK_STATE`,
`RECEIVE_BOOT_COMPLETED` and `POST_NOTIFICATIONS`. Nothing is sent over the network yet.

## Permissions (deployment)

Deployment and the agent (#3) apply these root commands after install, updates and reboots. Grant:

```sh
su -c pm grant com.jorge.locator android.permission.ACCESS_FINE_LOCATION
su -c pm grant com.jorge.locator android.permission.ACCESS_COARSE_LOCATION
su -c pm grant com.jorge.locator android.permission.ACCESS_BACKGROUND_LOCATION
su -c pm grant com.jorge.locator android.permission.POST_NOTIFICATIONS
```

Fix them by policy, so they cannot be changed in Android settings:

```sh
su -c pm set-permission-flags com.jorge.locator android.permission.ACCESS_FINE_LOCATION policy-fixed
su -c pm set-permission-flags com.jorge.locator android.permission.ACCESS_COARSE_LOCATION policy-fixed
su -c pm set-permission-flags com.jorge.locator android.permission.ACCESS_BACKGROUND_LOCATION policy-fixed
su -c pm set-permission-flags com.jorge.locator android.permission.POST_NOTIFICATIONS policy-fixed
```

Check: `su -c dumpsys package com.jorge.locator`; the runtime permissions section shows `granted=true` and
`POLICY_FIXED` in the flags of each one. To revoke one for testing, clear the flag first:
`su -c pm clear-permission-flags com.jorge.locator <PERMISSION> policy-fixed`, then
`su -c pm revoke com.jorge.locator <PERMISSION>`.

## One-shot fix

Each start command runs one location attempt. The notification shows «Obteniendo la ubicación» while it runs and
returns to «Atalaya activo» when done; the service keeps running. The one-shot has a 30 s time limit and tries, in
order: a high-accuracy position; if there is none in time, the last known position if it is at most 2 minutes old;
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

## Offline queue

Each one-shot report enters the offline queue: its fix and its sample, or the sample only when there is no fix. The
queue is persistent and private, one file per element under `/data/data/com.jorge.locator/files/queue/`, and survives
the process being killed and reboots. Each element gets a random client ID when it enters the queue; its ID and values
never change.

The queue is sent as batches of `POST /telemetry/{device}` (contract in `server/README.md`, "Telemetry intake"), at
most 500 fixes and 500 samples per batch, oldest first. Sending is tried on a new report, when the network comes back,
and on retries after a failure: 30 s, 1, 2, 4 and 8 min, then every 15 min. An element is deleted only after a `200`
whose body lists its client ID; resends carry the same client IDs, so the server keeps each element once. A `400`
batch is deleted and not resent. Elements older than 24 h are discarded, and over 5000 elements the oldest are
discarded first.

The device id is `<uuid>-<normalized device name>` (lowercase, `a-z0-9-`, the name cut to 27 characters). It is created
once, stored in `files/device-id` and never changes, even if the device name does; read it with root
(`su -c cat /data/data/com.jorge.locator/files/device-id`) for `atalaya-server device add`.

On the device nothing is sent yet: that needs the client certificate (#28) and the device API address (#29). Until
then reports wait in the queue and expire after 24 h.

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
fixed clock, a virtual-time clock and a fake notification surface that records what the service shows, runs and
stops. The last-fix cache is tested on a real temporary directory. The offline queue is tested on a temporary directory
against a local `MockWebServer`, with fake connectivity, a fake device name and the virtual-time clock. A manifest test
checks the merged debug manifest (`assembleDebug` builds it) for the nine allowed permissions, forbidden permissions and
service types, and the boot receiver. No test uses real time or waits.

## Manual checklist on the device

1. Open the app from the launcher: the status screen appears.
2. It shows "Atalaya Locator" and the same version that Android settings show for the app.
3. Each permission row shows "concedido" or "no concedido" as in Android settings; with approximate location only,
   "Ubicación precisa" shows "no concedido".
4. Grant or revoke a permission in Android settings, return to the app: the row shows the new state.
5. "Último fix" and "Conexión de comandos" show "sin datos". "Último envío al server" shows "sin datos" while the
   locator has sent nothing. "Elementos en cola" grows by 2 after a one-shot with fix (1 without fix).
6. There are no buttons and no permission dialog appears.
7. With the device language set to something other than Spanish, the screen is still in Spanish.

One-shot fix (permissions granted as in "Permissions (deployment)"):

8. Outdoors, run `su -c am start-foreground-service -n com.jorge.locator/.LocationService`: the notification shows
   «Obteniendo la ubicación» and within 30 s returns to «Atalaya activo» and stays. `su -c cat
   /data/data/com.jorge.locator/files/last.json` shows the five fields with a recent `ts`.
9. Move indoors without GPS signal and start it again: within 30 s the notification returns to «Atalaya activo» and
   `last.json` has `prov` `network`, or the earlier fix (same `ts`) if it is at most 2 minutes old.
10. Switch device location off and start it again, timing it: within 30 s the notification returns to «Atalaya
    activo» and stays, `last.json` is exactly `{"error":"no_fix"}`, and no other notification or dialog appears.
11. Disable Play services (`su -c pm disable-user --user 0 com.google.android.gms`) and repeat step 8: same result,
    `prov` `gps` or `network`. Re-enable with `su -c pm enable com.google.android.gms`.
12. Run the start command twice within 2 s: a single locator notification is visible throughout, back to «Atalaya
    activo» within 30 s of the first start; `last.json` holds one fix.
13. `cat /data/data/com.jorge.locator/files/last.json` without `su` fails with "Permission denied"; `su -c ls -l` on it
    shows the app user as owner and no permission for others.

Offline queue:

14. Fresh install, location granted, outdoors. Open the locator: "Último envío al server: sin datos" and "Elementos en
    cola: 0". Leave it, run the one-shot command, wait for the notification to go and open it: "Elementos en cola: 2".
    Switch device location off and repeat: "Elementos en cola: 3". "Último envío al server" stays "sin datos".
15. With the screen visible, run the one-shot from `adb shell`: "Elementos en cola" keeps its value N while visible;
    leave and return: N+2 (N+1 without fix). The screen has no control to send or empty the queue.
16. With N > 0, `am force-stop com.jorge.locator` and open: "Elementos en cola: N". Reboot and open: still N.
17. `ls -lR /data/data/com.jorge.locator/files` without `su` fails with "Permission denied"; with `su -c` the queue and
    `device-id` files belong to the app user and grant nothing to others.

Location service:

18. On a fresh install, run the grant, policy-fix and check commands: the check shows the four permissions granted and
    `POLICY_FIXED`; their toggles in Android settings cannot be changed.
19. Run the start command: the notification is silent, in the foreground, shows «Obteniendo la ubicación» then
    «Atalaya activo», with no buttons, position or time.
20. With the service idle, run the start command again: exactly one locator notification is visible; `su -c dumpsys
    activity services com.jorge.locator` lists one `.LocationService`.
21. Swipe the notification away: within 2 s «Atalaya activo» is back, with no sound or vibration.
22. Expand the notification and open the status screen: no stop button or action. Run
    `su -c am start-foreground-service -n com.jorge.locator/.LocationService -a STOP`: the notification stays.
23. Note `last.json`, run `su -c kill -9 $(pidof com.jorge.locator)` and wait up to 60 s: «Atalaya activo» returns
    without any command; `last.json` is unchanged.
24. Note `last.json`, run `su -c reboot`, unlock and do not open the app: «Atalaya activo» is visible; `last.json` is
    unchanged.
25. Clear the policy flag and revoke fine and coarse location; run the start command: «Obteniendo la ubicación» while
    it runs, then no locator notification; `last.json` is exactly `{"error":"no_fix"}`; the status screen shows
    «Ubicación precisa: no concedido».
26. With location granted, clear the policy flag and revoke `POST_NOTIFICATIONS`; run the start command: `last.json` is
    exactly `{"error":"no_fix"}`; `dumpsys activity services com.jorge.locator` shows no running `.LocationService`;
    the status screen shows «Notificaciones: no concedido».
27. Open Android settings › Apps › the locator › Permissions and run `su -c dumpsys package com.jorge.locator`: no
    camera, microphone, SMS or phone permission; the requested permissions are the nine listed above (plus
    `com.jorge.locator.` ones).
