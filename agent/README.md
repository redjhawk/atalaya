# Atalaya Agent

The root side of the device: a Magisk module (`atalaya-agent`). See `docs/GLOSSARY.md`, "atalaya-agent".

Component responsibilities:

- privileged package and permission operations,
- root persistence,
- XCover physical button handling (SOS, not yet),
- privileged SOS support (not yet).

Production package updates must be signed and verified before installation (ADR 0002). That pipeline does not exist
yet: today the module is installed by hand, for development only.

## What it does today (#3)

After each boot, a watchdog runs a cycle every 5 minutes. Each cycle:

1. If the locator is not installed but the agent has a local copy of its APK, it reinstalls it from that copy (#94),
   and then treats it as freshly installed. If there is no copy, it logs that the locator is gone and does nothing
   else.
2. If the locator was installed or updated since the last cycle (its APK path changed), it keeps a fresh local copy
   of its APK (#94), so it can put the locator back if it is removed.
3. If the locator was installed or updated since the last cycle, or one of its permissions is not granted, it grants
   its permissions again.
4. Every cycle, if the locator does not hold the call-screening role (`android.app.role.CALL_SCREENING`), it gives
   it back (#134), whether it was never assigned, lost after an update or removed in Settings.
5. If the locator is not running, it starts the location service idle, as after a boot.

A quiet cycle (installed, everything granted, role held and running) runs `pm path`, `dumpsys package`,
`cmd role get-role-holders` and `pidof`, and writes nothing and copies nothing.

## Contract with the locator

| | |
| --- | --- |
| Package | `com.jorge.locator` (`LOCATOR_PACKAGE` in `agent.conf`) |
| Permissions it grants | `ACCESS_FINE_LOCATION`, `ACCESS_COARSE_LOCATION`, `ACCESS_BACKGROUND_LOCATION`, `POST_NOTIFICATIONS`, `ACTIVITY_RECOGNITION` (#82), `SEND_SMS`, `CALL_PHONE`, `ANSWER_PHONE_CALLS` (#151, anti-theft alerts; the agent only grants them, it never sends or calls): eight in all, only those the installed locator declares |
| How it starts the service | `am start-foreground-service -n com.jorge.locator/.LocationService -a com.jorge.locator.action.BOOT`: idle, with no fix (ADR 0005) |
| Call-screening role | Every cycle, including a quiet cycle, it reads the holder with `cmd role get-role-holders --user 0 android.app.role.CALL_SCREENING`; if the locator is not the holder, `cmd role add-role-holder` gives it the role and logs `call screening role assigned`. A failure logs `call screening role failed` once per APK path and is retried every cycle (#134). No other role or package is touched. `READ_CONTACTS` is still granted by hand |
| How it reinstalls it | `pm install`/`pm install-multiple -r` from the local copy, when the locator is gone (#94) |
| What it reads | `pm path`, and from `dumpsys package com.jorge.locator` the permissions the locator declares and which are granted. In the locator's storage, only the one-word kiosk state file `/data/data/com.jorge.locator/files/kiosk-state` (`LOCKED` or `NORMAL`; contract in `docs/specifications/agent-kiosk-hardening/contract.md`) |
| What it writes | Its own log, `/data/adb/atalaya/agent.log` (64 KiB, one rotated file): times and events, with no location, ids or keys. A local copy of the locator's APK under `/data/adb/atalaya/apk/` (#94). The kiosk hardening it applied under `/data/adb/atalaya/kiosk/` |

**What it never does:**
- It never talks to the server, and holds no device key or certificate: anything to send goes through the locator
  (ADR 0003).
- It never captures or reads private content: no camera, microphone, screen, messages or traffic (SCOPE.md). The tests
  check that the module contains no network or capture commands.
- It never stops the locator.
- When it reinstalls the locator it reaches no network and installs no new artifact: the copy under
  `/data/adb/atalaya/apk/` is the bytes already on the device. The signed update channel for new builds is a separate,
  unbuilt pipeline (ADR 0002).

**Only declared permissions count.** A locator that does not declare one of them yet (before #83, activity recognition)
gets the others. The missing one is neither granted nor counted as revoked, so a quiet cycle still writes nothing. If
the permission state cannot be read, the agent grants all eight. Specification: `docs/specifications/agent-permissions/`.

**The permissions cannot be fixed by policy.** On the reference device, `pm set-permission-flags` refuses
`policy-fixed`; only a device owner (`DevicePolicyManager`) can set it. Instead, the agent grants a revoked permission
again within one cycle.

**Keeping the locator installed (#94).** When the locator is installed and its APK path changes (first sight,
install or update), the agent copies its APK files to `/data/adb/atalaya/apk/`. If a later cycle finds the locator
gone, it reinstalls it from that copy within one cycle. This defeats the ordinary "Uninstall" path, not root: anyone
with root and Magisk can still remove the module (`touch /data/adb/modules/atalaya-agent/remove` and reboot) or the
copy. That matches the project's own boundary (`SCOPE.md`): a tool to keep a consented device managed, not one that
hides from its owner.

An uninstall destroys the locator's key and certificate with its data, so a reinstalled locator is **not enrolled**
and does not report until it is enrolled again on site (`apps/locator/README.md`, ADR 0003). The agent cannot
re-enrol it — it holds no key or certificate — so after a reinstall it logs `enrolment needed`; it decides this from
the reinstall itself, not by reading anything in the locator's storage. Systemizing the locator so an uninstall is no
longer reachable, which also keeps the identity alive, is the follow-up #96. Specification:
`docs/specifications/locator-persistence/`.

## Kiosk hardening

The locator decides the kiosk state and writes it to `kiosk-state` (`LOCKED` or `NORMAL`). The agent reads it every
second, in its own loop, apart from the 5-minute watchdog. It applies the hardening within 10 s of `LOCKED` and
removes it within 10 s of `NORMAL`. A repeated state changes nothing. A missing, empty or unknown file is never read as
`LOCKED`. With no locator installed the state is `NORMAL`. Specification: `docs/specifications/agent-kiosk-hardening/`.

**What it does while `LOCKED`:**
- The kiosk becomes the home screen: `cmd role add-role-holder --user 0 android.app.role.HOME com.jorge.locator`, with
  no chooser.
- The notification shade, quick settings and Recents are disabled:
  `cmd statusbar send-disable-flag expand-notifications quick-settings recents`.
- Every app with a launcher icon is suspended (`pm suspend --user 0`), except the minimum list. A suspended app cannot
  be opened, and its notifications are hidden. Packages without an icon (for example Google Play services) are never
  suspended.
- Each second, if a screen outside the allowed screens is in front, the kiosk is started again within 2 s
  (`am start -n com.jorge.locator/com.jorge.locator.kiosk.ClockLockActivity`).

**The minimum list** is never suspended. It holds the locator, the phone app (`DIALER` role), the emergency app
(`EMERGENCY` role), the clock (the `SHOW_ALARMS` handler) and the packages of the optional `KIOSK_KEEP`. On a new vendor,
check this list first.

**The allowed screens** are the kiosk (or its `KioskHome` alias), the lock screen and power menu (`com.android.systemui`),
the emergency app and every screen whose class is in `KIOSK_ALLOWED_SCREENS`. By default that is the incoming call
screen, the alarm screen and the emergency dialer. The normal dialer is not allowed, so only emergency calls can be
made. The agent never touches the emergency call, SOS, an alarm, the volume or power keys.

**Playback in progress.** The agent reads `dumpsys media_session` and does not suspend an app that is playing, so its
music keeps going with the kiosk in front. Its screen is still not allowed. After a pause or stop, the next watchdog
cycle suspends it. The same cycle suspends a newly installed icon app.

**What it remembers for a reboot** (`/data/adb/atalaya/kiosk/`): that hardening is applied, the real launcher, the apps
it suspended (not those already suspended before), and the apps Android refused. After a reboot, it applies the
remembered hardening again at once, without waiting for the locator. It waits up to 120 s for a readable state. After
that, an unreadable state counts as `NORMAL`.

**How it is restored** on `NORMAL`: the remembered launcher gets the home role back, then
`cmd statusbar send-disable-flag none`, then `pm unsuspend` for exactly the apps it suspended. A package suspended before
hardening stays suspended. A failed step is retried each second. When nothing is left, the directory is cleared. If the
state turns `LOCKED` again during a partial restore, the unsuspended apps are suspended again at the next tick.

**Log lines** (no package names, ids or locations): `kiosk hardening applied`, `kiosk hardening removed`,
`kiosk: step home|bar failed`, `kiosk: restore step failed`, `kiosk: some packages cannot be suspended`. Each failure
is logged once per application. Refused packages are not retried until the next application.

**Manual rollback** of a hardened device without the module: run
`touch /data/adb/modules/atalaya-agent/disable` and reboot. Then run
`cmd role add-role-holder --user 0 android.app.role.HOME <launcher>`, `pm unsuspend --user 0 <pkg>` for each line of
`/data/adb/atalaya/kiosk/suspended`, and `cmd statusbar send-disable-flag none`.

## Configuration

Optional: `/data/adb/atalaya/agent.conf`, root only (see `module/agent.conf.example`).
- It holds `KEY=value` lines: `LOCATOR_PACKAGE`, `WATCH_INTERVAL` in seconds (at least 30), and for the kiosk
  `KIOSK_KEEP` (package names) and `KIOSK_ALLOWED_SCREENS` (class names), both space-separated.
- It is parsed, never run, and invalid values or unknown keys are ignored and logged.
- Nothing in it is secret, and no real configuration is kept in the repository.

## Layout

```text
module/
  module.prop          Magisk module identity (id atalaya-agent).
  customize.sh         Install hook: needs API 31+, sets file modes.
  service.sh           Magisk late_start service: starts the watchdog in the background.
  lib/agent.sh         The agent itself (POSIX sh; mksh on the device).
  lib/kiosk.sh         Kiosk hardening, its one-second loop.
  agent.conf.example   Configuration template.
  META-INF/…           Standard Magisk installer stub.
build.sh               Builds dist/atalaya-agent-<version>.zip (unsigned, reproducible file order and times).
tests/run.sh           Behaviour tests with fake pm, am, pidof, getprop and dumpsys.
```

## Commands

From the repository root:

```sh
sh agent/tests/run.sh             # tests under dash
busybox sh agent/tests/run.sh     # the same tests under busybox
shellcheck -x -s sh agent/build.sh agent/tests/run.sh agent/module/*.sh agent/module/lib/*.sh
agent/build.sh                    # → agent/dist/atalaya-agent-<version>.zip
```

The suite runs with `sh` and with `busybox sh`. The fakes also work with a busybox with standalone applets,
because the suite calls them through shell functions, which come before applets and `PATH`. The scope checks
use only options busybox `grep` supports, and a search error fails the check.

## Install for development (not production)

```sh
adb push agent/dist/atalaya-agent-0.4.0.zip /data/local/tmp/
adb shell "su -c 'magisk --install-module /data/local/tmp/atalaya-agent-0.4.0.zip'"
adb shell "su -c reboot"
```

To stop the watchdog until the next boot: `adb shell "su -c 'pkill -f atalaya-agent/service.sh'"`. To disable the
module: `adb shell "su -c 'touch /data/adb/modules/atalaya-agent/disable'"` and reboot. To remove it:
`adb shell "su -c 'touch /data/adb/modules/atalaya-agent/remove'"` and reboot.

To try one cycle without installing anything:

```sh
adb push agent/module /data/local/tmp/atalaya-agent-test
adb shell "su -c 'ATALAYA_DIR=/data/local/tmp/atalaya-agent-state; export ATALAYA_DIR; \
  . /data/local/tmp/atalaya-agent-test/lib/agent.sh; check_once \"\"'"
```

## Manual checklist on the device

1. The ZIP installs with `magisk --install-module`, printing "Atalaya agent: keeps the locator's permissions and
   service", and `/data/adb/modules_update/atalaya-agent/service.sh` is executable.
2. After a reboot, without opening anything, `su -c cat /data/adb/atalaya/agent.log` shows "agent started", and the
   locator's «Rastreo activo» notification is visible (before #83: «Atalaya activo»).
3. `su -c am force-stop com.jorge.locator`: within one cycle the log shows "locator started" and the notification is
   back.
4. Revoke background location in Android settings: within one cycle it is granted again (`dumpsys package`). With a
   locator that declares it (#83), the same for physical activity (`ACTIVITY_RECOGNITION`).
5. Reinstall the locator with `adb install -r`: the next cycle logs "permissions applied".
6. Remove the locator as call-screening app in Settings, or pick another call-screening app: within one cycle the log
   shows "call screening role assigned" and `cmd role get-role-holders --user 0 android.app.role.CALL_SCREENING` prints
   the locator.
7. Remove the role again and reboot: after the first cycle the log shows "call screening role assigned" and
   `cmd role get-role-holders` prints the locator.
8. `agent.log` contains no coordinates, device id, fingerprint or address.

Kiosk hardening, on the reference device (XCover, Android 14). First prove each command of the "Kiosk hardening"
section by hand, including the `statusbar` flags:

9. With the kiosk visible during a `LOCKED` slot: Home, Recents and swiping down the notification shade do not leave
   it.
10. A suspended app does not open.
11. Opening the normal dialer brings the kiosk back.
12. An emergency call, an alarm and answering an incoming call all work. At the end, the kiosk is visible.
13. Music playing when hardening is applied keeps playing. After you pause it, its app is suspended at the next cycle.
14. On `NORMAL`, the real launcher, the bar, quick settings and the apps come back.
15. After a reboot inside a slot, hardening comes back. After a reboot outside it, everything is restored.
