# Atalaya Locator

Kotlin Android application (package `com.jorge.locator`, minSdk 31, reference device Android 14).

The app runs an always-on location service besides a read-only status screen. The status screen shows the app name
and version, the state of the precise location, background location and notification permissions (`concedido` /
`no concedido`), the time of the last confirmed batch ("Último envío al server", `dd/MM/yyyy HH:mm` or "sin datos"),
the number of elements in the offline queue ("Elementos en cola"), "sin datos" for último fix and conexión de
comandos, and the enrolment ("Alta del device": state, device id, device API and certificate fingerprint). It requests
no permission and has no actions. Texts are always in Spanish.

## Location service

The service is always on as a location foreground service with one silent notification: «Rastreo activo» while idle
(«Rastreo reducido: batería baja» in reduced tracking, see "Continuous tracking"), «Obteniendo la ubicación» during a
one-shot. It has no buttons, no expanded text, no time and no position. When the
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

The manifest declares exactly twelve permissions: `ACCESS_FINE_LOCATION`, `ACCESS_COARSE_LOCATION`,
`ACCESS_BACKGROUND_LOCATION`, `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_LOCATION`, `INTERNET`, `ACCESS_NETWORK_STATE`,
`RECEIVE_BOOT_COMPLETED`, `POST_NOTIFICATIONS`, `ACTIVITY_RECOGNITION`, `SCHEDULE_EXACT_ALARM` and
`SYSTEM_ALERT_WINDOW` (the last two for the clock kiosk). Reports reach the server only once
enrolment is complete (see "Sending").

## Continuous tracking

While the service runs, tracking is always on; no command, setting or button switches it off (ADR 0006).

- Still and moving come from activity recognition (Google Play services): `STILL` is still; any other activity, no
  data yet or no recognition at all counts as moving.
- Moving: one high-accuracy location request (GPS and Wi-Fi), at most every 2 min and 50 m, whatever the accuracy of
  its readings: it never changes with `acc`. Without Google Play services it is a request to the platform network
  provider. Requests do not wait for an accurate location (`waitForAccurateLocation` off).
- On `STILL`: one high-accuracy reading (network without Google Play services) within 30 s is stored as the stop
  point, whatever its distance and accuracy; then no active request stays open until movement resumes.
- With recognition, 10 min in moving without a point at 50 m or more from the previous one go still as on `STILL`
  (stop point, then no active request). A start while already still closes its last active request at most 10 min
  30 s later. Without recognition this timeout does not apply.
- Moving resumes on any activity other than `STILL`, on leaving `STILL`, or on a passive reading at 50 m or more from
  the last point.
- Passive readings (from other apps) are stored when they are 50 m or more from the last point.
- Points enter the offline queue as fixes without sample and are sent at once when there is network. `last.json` stays
  the last one-shot. No coordinate is written to logs.
- `ACTIVITY_RECOGNITION` is granted by the agent (#82):
  `su -c pm grant com.jorge.locator android.permission.ACTIVITY_RECOGNITION`. Without it, tracking runs as always
  moving. When it is granted while the service already runs, it is used at the next order or at most 5 min later,
  without restarting anything.
- Reduced tracking (low battery): below 15 % and not charging, tracking goes reduced; charging or reaching 20 % returns
  it to normal (between 15 % and 19 % the mode is kept). The battery alone decides; no command, setting or button
  does. While reduced, the moving request asks balanced (network without Google Play services) at most every 15 min
  and 50 m, never with high accuracy, and with recognition 30 min without a stored point go still. The stop point is
  balanced; going reduced while it is being taken drops it and goes still. Still and passive readings work as in
  normal tracking, and points are sent at once as usual.
  The notification reads «Rastreo reducido: batería baja» instead of «Rastreo activo». A one-shot («Actualizar
  ahora») is unchanged. The mode is not stored: each service start decides it from the current battery.
- Tracking state: each battery and network sample carries the tracking state, by priority `no_permission` (no
  location permission), `reduced` (low battery), `still` (with `since`, when the stop began) and `moving`. The service
  sends one sample with the state at start (the one-shot report on «Actualizar ahora»). After that it sends one on each
  change: going still, moving again, a reduced mode change. It checks the location permission every 30 s while
  running. State samples go through the offline queue like any sample. The panel shows the state of the latest sample.

## Permissions (deployment)

Deployment and the agent (#3) apply these root commands after install, updates and reboots. Grant:

```sh
su -c pm grant com.jorge.locator android.permission.ACCESS_FINE_LOCATION
su -c pm grant com.jorge.locator android.permission.ACCESS_COARSE_LOCATION
su -c pm grant com.jorge.locator android.permission.ACCESS_BACKGROUND_LOCATION
su -c pm grant com.jorge.locator android.permission.POST_NOTIFICATIONS
```

**They cannot be fixed by policy from the shell.** On the reference device (SM-G525F),
`pm set-permission-flags … policy-fixed` fails with "specified flag policy-fixed is not one of [review-required,
revoked-compat, revoke-when-requested, user-fixed, user-set]". Only a device owner can set that flag, through
`DevicePolicyManager`. Instead, the agent checks the four permissions on each watchdog cycle, every 5 min by default,
and grants any revoked one again (`agent/README.md`). A permission revoked in Android settings therefore comes back
within one cycle.

Check: `su -c dumpsys package com.jorge.locator`; the runtime permissions section shows `granted=true` for each one. To
revoke one for testing, stop the agent's watchdog first (see `agent/README.md`), then run
`su -c pm revoke com.jorge.locator <PERMISSION>`.

## One-shot fix

Each start command runs one location attempt. The notification shows «Obteniendo la ubicación» while it runs and
returns to «Rastreo activo» when done; the service keeps running. The one-shot has a 30 s time limit and tries, in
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
batch is deleted and not resent. Elements older than 7 days are discarded, and over 5000 elements the oldest are
discarded first.

The device id is `<uuid>-<normalized device name>` (lowercase, `a-z0-9-`, the name cut to 27 characters). It is created
once, stored in `files/device-id` and never changes, even if the device name does; read it with root
(`su -c cat /data/data/com.jorge.locator/files/device-id`) for `atalaya-server device add`.

Until enrolment is complete, nothing is sent: reports wait in the queue and expire after 7 days (see "Sending").

## Enrolment

Enrolment is manual and on site, over `adb` (ADR 0003, #28). The key is an EC P-256 key generated inside Android
Keystore: it cannot be exported and never leaves the device; on the reference device it lives in the TEE (#10). Nothing
real (address, certificate, fingerprint, key) is ever written in the code or the repository: everything is provisioned
on the device and kept in its private storage, `/data/data/com.jorge.locator/files/enrolment/`.

The actions are broadcasts to `.enrolment.EnrolmentReceiver`, which the manifest protects with
`android.permission.DUMP`: the `adb` shell and root hold it, installed apps cannot. Each one answers in the
`am broadcast` output: `result=-1` (done) or `result=0` (refused), and a message in `data`.

An uninstall destroys the key and the certificate, so a reinstalled locator must be enrolled again. The step-by-step
runbook for the first enrolment and for re-enrolment (replace the key, then `set-fingerprint` for the same device) is
`docs/OPERATIONS.md`, section 2. The optional FDN (fixed dialing numbers) hardening of the SIM is done by hand once
and is not managed by the locator; its runbook is `docs/OPERATIONS.md`, section 9.

```sh
R=com.jorge.locator/.enrolment.EnrolmentReceiver

# 1. Device API address: https://<host>[:port], no path. Stored in files/enrolment/device-api.
adb shell am broadcast -n $R -a com.jorge.locator.action.PROVISION_API --es url https://api.example.invalid

# 2. Generate the key and write the CSR (subject CN=<device id>) to files/enrolment/device.csr; the message also
#    prints it. Repeating it keeps the key; add `--ez replace true` to replace it (the certificate is then dropped).
adb shell am broadcast -n $R -a com.jorge.locator.action.GENERATE_KEY
adb shell su -c cat /data/data/com.jorge.locator/files/enrolment/device.csr > device.csr
```

3. Have the CSR signed by the zone's Cloudflare client CA (SSL/TLS › Client Certificates › Create certificate › "Use
   my private key and CSR"), and save the certificate as `device.pem`. See `docs/SETUP.md`, section 1.

```sh
# 4. Import it. The value may be the PEM, base64 of the PEM or base64 of the DER; base64 keeps it on one line.
#    It must certify this device's key and be valid now. Stored in files/enrolment/device.crt.
adb shell am broadcast -n $R -a com.jorge.locator.action.IMPORT_CERTIFICATE --es certificate "$(base64 -w0 device.pem)"
```

The answer to step 4 is the server command to run on the server host, with the device id and the certificate's
SHA-256 fingerprint: `atalaya-server device add <device id> "<name>" <fingerprint>` (`server/README.md`, "Device
enrolment"). The status screen then shows «Alta: completa, válida hasta …» and the same fingerprint.

## Sending

The queue is sent to `POST {device API}/telemetry/{device id}` over HTTPS with mutual TLS (ADR 0003, #29). In each
handshake the client presents the certificate imported at enrolment, signed by its Keystore key. No other credential is
sent: no `Authorization` header, no Bearer and no cookie. The server is trusted through the system's CAs.

Sending starts only once enrolment is complete and a device API is provisioned. Until then the status screen shows
«Envío al server: detenido hasta completar el alta», and reports stay queued. If the key is replaced, the old certificate
is no longer presented, and sending stops until a new one is imported. The certificate is read at each handshake, so an
import takes effect on the next connection, without restarting the app.

## Command connection

While the location service runs, the locator keeps a WebSocket open to `{device API}/ws/{device id}` (#31; server side:
`server/src/command_connection.rs`). It uses the same mutual TLS client as sending, with no other credential. The
server sends each command as JSON (`{"id":7,"type":"REQUEST_LOCATION","status":"sent","created_at":…}`).

- `REQUEST_LOCATION` runs a one-shot fix, as the start command does («Obteniendo la ubicación»). The fix is queued and
  sent at once. The command is then answered over the same connection with `{"id":7,"status":"ok"}`, or `"error"`
  when no fix was obtained or the service cannot run in the foreground.
- A command of another type is answered with `"error"` and nothing runs.
- If the connection dropped while the fix was running, the ack goes to `POST {device API}/commands/{device id}/ack`.
  If that fails too, the ack is kept in memory and sent again when the connection opens.
- The server marks a command `sent` when it delivers it. There is no separate "received" ack: `sent` is that state,
  and the device's ack is the final one.
- **Reconnection:** after a drop, the locator opens the connection again after 2 s, then 4, 8, 16, 32, 64 and 128 s,
  and then every 5 min. An open connection resets the waits. When the network comes back, or enrolment completes,
  it connects at once.
- **Pending commands (#32):** each time the connection opens, the locator also asks
  `GET {device API}/commands/{device id}` for the commands left pending while it was down, runs them and acks them.
  The server also sends its pending commands over the new connection, and delivers each one only once, by one of the
  two ways. A command asked for without coverage is therefore carried out when the network comes back, without
  asking again.
- **Each command runs once:** the ids already carried out are kept with their status in `files/commands-done` (the
  last 200), across restarts. A command delivered again is not run; it is acked again with the same status, and the
  server answers a repeated ack without change.
- It does not connect without network, nor until enrolment is complete.
- The server pings every 30 s, and OkHttp answers. The locator also pings every 25 s, so a dead connection is
  detected from both sides.

The status screen's «Conexión de comandos» row shows `conectada`, `conectando`, `desconectada, reconectando` or
`sin alta`.

## Clock kiosk

Inside a lock schedule (#127) or after a `LOCK` command, the locator covers the screen with a full-screen clock kiosk
(#128): the 24 h time, the date in Spanish and the battery level, with no button or control. Back does nothing; the
kiosk does not appear in Recents. It never blocks the emergency call, alarms, calls or audio, does not keep the screen
on, does not wake it, and does not touch the lock screen; when another screen comes over it, the next re-application
(schedule change, command, time or zone change, service start) brings it back.

- Schedules are fetched from `GET {device API}/lock-schedules/{device id}` when the service starts and on
  `RELOAD_LOCK_SCHEDULES`, and stored in `files/lock-schedules.json`. They apply in the device time zone (ADR 0007)
  without network: a failed fetch keeps the stored set. A different set from the server ends the order in force.
- `LOCK` shows the kiosk and `UNLOCK` hides it, whatever the schedule; the order (in `files/lock-order.json`) rules
  until the next schedule change, and survives restarts. The ack is `ok` once applied, `error` when Android refuses to
  show the kiosk (no overlay permission). The `reason` field (`schedule`, `manual`) changes nothing.
- An alarm at the next change (exact with `SCHEDULE_EXACT_ALARM`, inexact otherwise) applies the schedule even with no
  service running. The time and zone broadcasts re-evaluate it.
- Each decision is published for the agent (#192) in `files/kiosk-state`: exactly `LOCKED\n` or `NORMAL\n` (ASCII, no
  BOM). The write is atomic (temporary file renamed over it), happens before the kiosk is shown or hidden, and only
  when the decision changes; the first evaluation of a process always rewrites it. A failed write never blocks the
  kiosk.
- The manifest alias `.kiosk.KioskHome` targets `ClockLockActivity` and declares `MAIN` with the `HOME` and `DEFAULT`
  categories, so the agent can make the kiosk the home app while locked. `ClockLockActivity` itself is unchanged.

Deployment grants both permissions with root after install and updates (`appops`):

```sh
su -c appops set com.jorge.locator SCHEDULE_EXACT_ALARM allow
su -c appops set com.jorge.locator SYSTEM_ALERT_WINDOW allow
```

Manual checklist for the kiosk (real enrolment, both permissions granted):

1. Create a schedule from the panel starting in two minutes: the kiosk appears at its start and goes at its end.
2. With the kiosk shown, press Back: nothing happens. Open Recents: the kiosk is not listed.
3. With the kiosk shown, open the emergency call from the lock screen and dial: it works. An alarm rings and audio
   plays over it; after the alarm, the kiosk comes back at the next re-application.
4. Send `LOCK` and `UNLOCK` from the panel: the kiosk appears and goes within seconds; both commands are `ok`.
5. Turn on airplane mode before a slot (without network): the kiosk still appears and goes on time.
6. With the screen off when a slot starts, the screen stays off; unlocking shows the kiosk.
7. Reboot inside a slot: after unlocking, the kiosk is shown without opening the app.
8. In Doze, the change applies within the allowed delay; revoke `SCHEDULE_EXACT_ALARM` and it still applies, maybe later.
9. Revoke `SYSTEM_ALERT_WINDOW` and send `LOCK`: the command is `error` and nothing is shown.

## Call policy

The locator screens calls with the system call-screening role (`LocatorCallScreeningService`); it never replaces the
phone app. The policy has three modes:

- `OFF`: every call is placed and rings, hidden callers too (the default, also when no policy is saved).
- `ALL_CONTACTS`: only numbers of the device contacts are placed or ring. Without `READ_CONTACTS` every call is cut.
- `EXPLICIT_LIST`: only the numbers of the policy's allowed list; the contacts are not read.

Numbers are compared in E.164. A national number is read with the policy's default region: `600 00 00 01` is
`+34600000001` with `ES` and `+33600000001` with `FR`. Numbers are read by the numbering plan of any region (for
example `03-1234-5678` with `JP`); the trunk `0` is optional. Numbers with `+` or `00` need no region. A number not
valid in the region (an impossible length, or any national number with an unknown region such as `ZZ`) is blocked
while the restriction is active. A number that cannot be normalized, and a hidden caller, are blocked in both
restricted modes. A blocked outgoing call is cut before it is
placed; a blocked incoming call is rejected silently, with no ring and no notification from the locator.

Emergency numbers (as the SIM and country define them) are always placed, in every mode. After an emergency
call is dialed, incoming calls ring for 2 hours counted from the dial, hidden ones too; another emergency dial inside
the window starts the 2 hours again from that dial. Limitation: Android does not hand emergency calls to a screening
app and the locator does not read the phone state, so an emergency call longer than 2 hours leaves no window at
hang-up; Android's own emergency callback handling comes first. The window survives a restart of the locator or the
device: only its end time is stored (no number, direction or other data), in `emergency-window.txt` in private
storage; it is never sent and is deleted once the window ends.

The saved policy (`call-policy.json` in private storage) decides every call, without network. The locator requests
the policy at service start and on the `UPDATE_CALL_POLICY` command; a failed request keeps the saved policy. Without
the role, a restricting policy is saved, cuts nothing and the command is acked `error`. No call log is kept or sent,
and nothing about calls is logged.

Grant the permission and the role as root (granting or revoking takes effect on the next call):

```sh
su -c pm grant com.jorge.locator android.permission.READ_CONTACTS
su -c cmd role add-role-holder android.app.role.CALL_SCREENING com.jorge.locator 0
```

Manual checklist on the reference device (Android 14), with fake test numbers such as `+34600000001`:

1. Set `EXPLICIT_LIST` without network (airplane mode after the policy arrives): an allowed outgoing call is placed and
   any other outgoing call is cut.
2. Incoming calls from numbers outside the list do not ring, vibrate or show a call screen; listed ones ring.
3. In `ALL_CONTACTS`, a contact with two numbers is allowed on both.
4. Dial the test emergency number of the network (or the operator's test line): it is placed in every mode; an
   incoming not allowed call rings during the 2 hours after dialing.
5. The policy still decides after rebooting without network.
6. In `EXPLICIT_LIST`, place an outgoing call to a contact that is not in `EXPLICIT_LIST`: note whether it is cut
   (Android may not screen calls to contacts; report the result to the owner).

## Contact sync

The locator sends the agenda to the server (`POST {api}/contacts/{device id}/sync`) as a whole snapshot.
It sends name and number only: no email, notes, photo or address is read. A contact with several numbers gives one entry per number;
a contact without a name is named by its number; names are cut to 100 characters; repeated entries are sent once; at
most 5000 entries are sent, ordered by name and number. An empty agenda sends an empty list.

Numbers are normalised to E.164 with libphonenumber. National numbers are read in the default region of the
call policy (`GET {api}/policies/{device id}/call`, `default_region`), asked before every sync and kept in
`contact-sync.json`; until one is obtained the region is `ES`. Numbers that cannot be normalised are skipped.

Triggers:

- service start (also after a reboot or process death);
- an agenda change, sent 10 s after the last change of a burst;
- 24 hours after the last accepted sync, without changes.

Only a `200` answer is accepted. A failure (no network, timeout, not enrolled, any other answer) is retried after
30 s, doubling up to 30 min; the network coming back sends a pending retry at once, and an agenda change replaces it.
Every attempt reads the agenda again. `contact-sync.json` holds only the region and the next periodic time.

Without `READ_CONTACTS` nothing is read or sent and nothing is retried; the next trigger checks again. The app never
asks the person; the operator grants it with root:

```sh
adb shell su -c pm grant com.jorge.locator android.permission.READ_CONTACTS
```

Manual checklist on the reference device (Android 14), with fake numbers such as `+34600000001`:

1. A contact with two numbers is sent as two entries with the same name.
2. A deleted contact disappears from the next sync, 10 s after the change.
3. A change without network is sent as soon as the network returns.
4. After the `pm grant` above, the next service start sends the agenda; after a reboot it is sent again.

## Anti-theft alerts

The locator alerts the anti-theft events of the device by SMS and phone call to the alert numbers set on the panel.
It queries `GET {api}/anti-theft-alerts/{device id}` at service start, on the `RELOAD_ANTI_THEFT` command (acked `ok`
after a `200`, `error` otherwise) and when the network returns after a failed query. The last `200` answer (device
name, activation in force with its end, alert numbers) is kept in `files/anti-theft-alerts.json`, with the events
already alerted and the results not yet sent, so the locator alerts without network and never alerts an event twice,
also after a restart.

Texts (device zone, `HH:MM`), then a second line with the newest fix the device already has:

- `Atalaya: modo antirrobo ACTIVADO en <device>, <hour>`
- `Atalaya: modo antirrobo RENOVADO en <device> hasta las <hour + 1 h>`
- `Atalaya: modo antirrobo DESACTIVADO en <device>, <hour>`
- `Atalaya: modo antirrobo TERMINADO en <device> a las <hour> (1 hora sin renovar)`
- `Ubicación de las <HH:MM>, ±<m> m: https://www.openstreetmap.org/?mlat=<lat>&mlon=<lon>#map=17/<lat>/<lon>`, or
  `Sin ubicación` without a fix.

Order: every SMS first, then the calls, both in the order of the list. Each call is hung up after 30 s from the
start of dialing; the next one starts after it. Alerts never overlap. When a query brings several new events, only
the latest event is alerted and the others are reported `not_sent_offline`; an activation that started and closed
while the device had no network sends nothing. The end alert (`TERMINADO`) is sent by the device itself at the end of
the stored activation, with or without network. Every result is posted to `POST {api}/anti-theft-alerts/{device
id}/results` as soon as it is known; without network it is kept and posted later. Nothing of the alerts is logged.

Permissions, granted by the agent with root:

```sh
adb shell su -c pm grant com.jorge.locator android.permission.SEND_SMS
adb shell su -c pm grant com.jorge.locator android.permission.CALL_PHONE
adb shell su -c pm grant com.jorge.locator android.permission.ANSWER_PHONE_CALLS
```

Without `SEND_SMS` every SMS is `failed` with `no_permission`; without `CALL_PHONE` every call is. Without
`ANSWER_PHONE_CALLS` the calls cannot be hung up: they are `done` and stay up until the other side ends them. The call
policy does not cut the alert calls, whatever its mode. When the SIM has fixed dialing (`FR-FDN`) on, the alert numbers
must be in its list, or the SMS and calls fail.

Manual checklist on the reference device, with fake numbers such as `+34600000000`:

1. Activate the anti-theft mode on the panel: each number gets the `ACTIVADO` SMS with the map link, then a call that
   is hung up at 30 s.
2. Let the activation end without network: the `TERMINADO` SMS and the calls go out at the end; with network back, the
   panel shows the results.
3. Revoke `ANSWER_PHONE_CALLS`: the call is not hung up and the panel still shows it `done`.

## Anti-theft high-frequency tracking

While the anti-theft mode of the device is active on the server, the locator tracks at high frequency. The state comes
only from `GET /anti-theft-status/{device}` (`{"active": …, "ends_at": …}`), asked at three moments: on
`ANTI_THEFT_CHANGED` (over the command connection or among the pending commands; acked `ok` when a valid answer was
obtained, `error` otherwise), at service start, and every time the command connection opens (before the pending
commands run). There is no periodic query and a failed query is not retried.

Each valid answer is saved in `files/anti-theft.json`. At service start the saved state is used at once, also
without network, so a restart or reboot keeps the mode until its `ends_at`. The mode ends at `ends_at` by the device
clock (no request to the server is needed), or as soon as an answer says it is not active.

In high frequency one request of 30 s, distance 0 m and high accuracy is open (the `gps` provider without Google Play
services), quiet or moving: every reading is a point, sent at once with network and queued without it. Passive
readings still count only at 50 m. Under 5 % unplugged the locator uses reduced tracking instead; plugging in or
reaching 5 % returns to high frequency. Samples report the state `anti_theft`. The notification does not change: it
still reads «Rastreo activo» (or «Rastreo reducido: batería baja» under the 15 % / 20 % rule). On leaving, the locator
goes back to normal tracking in motion and the no-movement count starts then. There is no switch on the device: no
intent, setting, button or screen enters or leaves the mode.

Manual checklist on the reference device (Android 14, real enrolment):

1. Activate from the panel: a new point appears on the map within 60 s, and then every 30 s, also with the device
   still on a table.
2. The panel map status block reads «Rastreo: antirrobo»; the notification still reads «Rastreo activo».
3. `dumpsys location` (as root, `su -c`) lists one request of `com.jorge.locator` with a 30 s interval.
4. Then deactivate from the panel: after the stop point appears, `dumpsys location` lists no active request of
   `com.jorge.locator`.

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
stops. The last-fix cache is tested on a real temporary directory. The enrolment is tested on a temporary directory
with a software key standing in for Android Keystore and throwaway test certificates (`enrolment/Fixtures.kt`); the
CSR is decoded and its signature checked against the key. The offline queue is tested on a temporary directory
against a local `MockWebServer`, with fake connectivity, a fake device name and the virtual-time clock. A manifest test
checks the merged debug manifest (`assembleDebug` builds it) for the ten allowed permissions, forbidden permissions and
service types, and the boot receiver. Continuous tracking is tested through a fake tracking provider (active requests,
passive listener, delivered readings) and a fake activity recognition. No test uses real time or waits.

## Manual checklist on the device

1. Open the app from the launcher: the status screen appears.
2. It shows "Atalaya Locator" and the same version that Android settings show for the app.
3. Each permission row shows "concedido" or "no concedido" as in Android settings; with approximate location only,
   "Ubicación precisa" shows "no concedido".
4. Grant or revoke a permission in Android settings, return to the app: the row shows the new state.
5. "Último fix" shows "sin datos" and, before enrolment, "Conexión de comandos" shows "sin alta". "Último envío al server" shows "sin datos" while the
   locator has sent nothing. "Elementos en cola" grows by 2 after a one-shot with fix (1 without fix).
6. There is ningún botón salvo el del modo antirrobo, and no permission dialog appears.
7. With the device language set to something other than Spanish, the screen is still in Spanish.

Anti-theft section (real enrolment, network available):

- Open the screen with no current activation: the section «Modo antirrobo» shows «Modo antirrobo: inactivo» and the
  button «Activar modo antirrobo».
- Tap it once: the section shows «activando…» and then «Modo antirrobo: activo hasta HH:MM», one hour later, with no
  button. The panel shows the activation and its history has one event `ACTIVATED` with `by` `device`.
- Activate from the panel, return to the screen: it shows «activo hasta» the panel's end time, with no button.
- With airplane mode on, open the screen: «Modo antirrobo: no se pudo consultar» and «Reintentar». Turn airplane mode
  off and tap «Reintentar»: the real state appears.
- With the section inactive, turn airplane mode on and tap «Activar modo antirrobo»: «Modo antirrobo: inactivo» and
  «No se pudo activar el modo antirrobo»; nothing is sent later on its own.

One-shot fix (permissions granted as in "Permissions (deployment)"):

8. Outdoors, run `su -c am start-foreground-service -n com.jorge.locator/.LocationService`: the notification shows
   «Obteniendo la ubicación» and within 30 s returns to «Rastreo activo» and stays. `su -c cat
   /data/data/com.jorge.locator/files/last.json` shows the five fields with a recent `ts`.
9. Move indoors without GPS signal and start it again: within 30 s the notification returns to «Rastreo activo» and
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

18. On a fresh install, run the grant and check commands: the check shows the four permissions granted. With the agent
    installed, revoke one in Android settings: it is granted again within one watchdog cycle.
19. Run the start command: the notification is silent, in the foreground, shows «Obteniendo la ubicación» then
    «Rastreo activo», with no buttons, position or time.
20. With the service idle, run the start command again: exactly one locator notification is visible; `su -c dumpsys
    activity services com.jorge.locator` lists one `.LocationService`.
21. Swipe the notification away: within 2 s «Rastreo activo» is back, with no sound or vibration.
22. Expand the notification and open the status screen: no stop button or action. Run
    `su -c am start-foreground-service -n com.jorge.locator/.LocationService -a STOP`: the notification stays.
23. Note `last.json`, run `su -c kill -9 $(pidof com.jorge.locator)` and wait up to 60 s: «Rastreo activo» returns
    without any command; `last.json` is unchanged.
24. Note `last.json`, run `su -c reboot`, unlock and do not open the app: «Rastreo activo» is visible; `last.json` is
    unchanged.
25. With the agent's watchdog stopped, revoke fine and coarse location; run the start command: «Obteniendo la ubicación» while
    it runs, then no locator notification; `last.json` is exactly `{"error":"no_fix"}`; the status screen shows
    «Ubicación precisa: no concedido».
26. With location granted and the agent's watchdog stopped, revoke `POST_NOTIFICATIONS`; run the start command: `last.json` is
    exactly `{"error":"no_fix"}`; `dumpsys activity services com.jorge.locator` shows no running `.LocationService`;
    the status screen shows «Notificaciones: no concedido».
27. Open Android settings › Apps › the locator › Permissions and run `su -c dumpsys package com.jorge.locator`: no
    camera, microphone, SMS or phone permission; the requested permissions are the nine listed above (plus
    `com.jorge.locator.` ones).

Enrolment (use a placeholder address and a certificate from a test CA, never the real ones, unless enrolling for
real):

28. Fresh install, open the locator: «Alta: sin alta», «Device API: sin configurar», and the device id.
29. `adb shell dumpsys package com.jorge.locator` lists `.enrolment.EnrolmentReceiver` with the permission
    `android.permission.DUMP`, so no installed app can send the enrolment actions.
30. Run step 1 with `http://…` and with a path: `result=0`. Run it with `https://api.example.invalid`: `result=-1`;
    the screen shows that address.
31. Run step 2: `result=-1`, the message shows the CSR; `openssl req -in device.csr -noout -verify -subject` says the
    signature is OK and the subject is `CN=<device id>`. The screen shows «Alta: falta el certificado».
32. Run step 2 again: the message says the key is kept, and the new CSR has the same public key
    (`openssl req -in device.csr -noout -pubkey`).
33. Sign the CSR, run step 4: `result=-1` with the `device add` command; its fingerprint matches
    `openssl x509 -in device.pem -noout -fingerprint -sha256` (lowercase, no colons). The screen shows «Alta: completa».
34. Run step 4 with a certificate for another key: `result=0`, the state does not change.
35. Run step 2 with `--ez replace true`: the screen goes back to «Alta: falta el certificado»; the old certificate is
    no longer accepted by step 4.

Sending (needs a real enrolment: a certificate from the zone's client CA and the device enrolled on the server):

36. Before step 4, the screen shows «Envío al server: detenido hasta completar el alta», and «Elementos en cola» grows
    with each one-shot.
37. After step 4 and `device add` on the server: the screen shows «Envío al server: activo, con el certificado de
    cliente». Within a minute «Elementos en cola» drops to 0 and «Último envío al server» shows the time.
38. On the server, `GET /locations/<device id>/latest` returns the last fix.
39. Run `atalaya-server device revoke <device id>` (or enrol another fingerprint): later sends are refused, and
    reports stay queued.

Command connection (real enrolment, network available):

40. With the service running, the screen shows «Conexión de comandos: conectada» within a few seconds.
41. Ask for a location from the panel: «Obteniendo la ubicación» appears at once, and within 30 s the command is `ok`
    on the server and the panel shows the new fix.
42. Turn on airplane mode for a minute: the row shows «desconectada, reconectando». Turn it off: «conectada» again
    within a few seconds.
43. With airplane mode on, ask for a location from the panel; the command stays `pending`. Turn airplane mode off:
    the device reconnects and runs the pending command once: one «Obteniendo la ubicación», the command `ok` on the
    server. `su -c cat /data/data/com.jorge.locator/files/commands-done` lists its id with `ok`.

Continuous tracking (real enrolment, `ACTIVITY_RECOGNITION` granted):

44. With network on, note the time and walk 20 min outdoors, reloading today's map every few minutes: at least 4 new
    points appear on the trace, each within 1 min of the time shown for it.
45. After a walk, leave the device on a table for 1 h and run `su -c dumpsys location` at about 2, 30 and 60 min: one
    new point near the table appears, and no output lists an active request of `com.jorge.locator` (a passive one
    may appear).
46. Then pick the device up and walk 10 min: `su -c dumpsys location` lists an active request of `com.jorge.locator`
    and new points appear on the map.
47. With airplane mode on and Wi-Fi off, walk 15 min: «Elementos en cola» stays above 0. Switch airplane mode off and
    reload the map: the points of the walk appear, each once.
48. Run `su -c reboot`, unlock without opening the locator and walk 10 min: new points appear on the map.
49. During step 44, save `adb logcat --pid=$(adb shell pidof com.jorge.locator)` to a file and search it for the
    coordinate digits of a point on the map: none is found.
50. The notification shows «Rastreo activo» while still and while walking; during a one-shot it shows «Obteniendo la
    ubicación» and then «Rastreo activo» again. No button, action or setting pauses or stops tracking.
51. With the device on a table, run `su -c kill -9 $(pidof com.jorge.locator)` and leave it still. Run
    `su -c dumpsys location` at about 1, 11 and 30 min: at 11 and 30 min no active request of `com.jorge.locator` is
    listed, and no `gps` request of it appears in any of the three (outside the one-shot and high accuracy in motion).
52. Then walk 5 min: `su -c dumpsys location` lists an active request of `com.jorge.locator`.

High accuracy in motion (Google Play services, `ACTIVITY_RECOGNITION` granted):

53. While walking or in a car, run `su -c dumpsys location`: a high-accuracy request of `com.jorge.locator` is listed.
54. Then stop and leave the device still; after the stop point appears, run `su -c dumpsys location`: no active
    request of `com.jorge.locator` is listed (a passive one may appear). Then use the device normally for a day and
    run `dumpsys batterystats` as root (`su -c`) as in #89: note the locator's consumption and GPS time, and review
    the day trace on the panel map.

Reduced tracking (Google Play services, `ACTIVITY_RECOGNITION` granted; end every step with
`su -c dumpsys battery reset`):

55. With «Rastreo activo» shown, run `su -c dumpsys battery set level 10` and `su -c dumpsys battery unplug`: within
    1 min the notification reads «Rastreo reducido: batería baja». Run `su -c dumpsys battery reset`: within 1 min it
    reads «Rastreo activo» again. There is one notification throughout.
56. Run `set level 14` and `unplug`: «Rastreo reducido: batería baja». Then `set level 17`: still «Rastreo reducido:
    batería baja». Then `set level 20`: «Rastreo activo».
57. In reduced tracking (step 55 before the reset), walking or in a car, run `su -c dumpsys location`: one request of
    `com.jorge.locator` is listed, balanced with a 15 min interval; none of provider `gps` nor of high accuracy.
58. In reduced tracking, press «Actualizar ahora» on the panel map: a new fix appears; the notification shows
    «Obteniendo la ubicación» and then «Rastreo reducido: batería baja» again.
59. Start the service (`BOOT` or «Actualizar ahora») and open the panel map: the status block reads «Rastreo: en
    movimiento» (or «reducido (batería baja)» at low battery).
60. Leave the phone still on a table for 10 min and reload the panel map: «Rastreo: parado desde HH:MM», the local time
    the phone stopped. Walk again for a few minutes and reload: «Rastreo: en movimiento».
61. Run `su -c dumpsys battery set level 14` and `su -c dumpsys battery unplug`, wait 1 min and reload the panel map:
    «Rastreo: reducido (batería baja)». Run `su -c dumpsys battery reset`.
62. Revoke the location permission in the system settings while the service runs and reload the panel map within
    1 min: «Rastreo: sin permiso de ubicación», unless Android killed the process first. Grant it again.

Late grant of activity recognition (Google Play services):

63. Run `su -c pm revoke com.jorge.locator android.permission.ACTIVITY_RECOGNITION`, then
    `su -c am start-foreground-service -n com.jorge.locator/.LocationService`. Run
    `su -c pm grant com.jorge.locator android.permission.ACTIVITY_RECOGNITION` without opening the locator and leave
    the device on a table. After 10 min, `su -c dumpsys location` lists no active request of `com.jorge.locator` (a
    passive one may appear), today's map shows a stop point near the table, and only one notification of the locator
    is visible, still «Rastreo activo».
