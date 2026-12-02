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

1. If the locator is not installed, it logs that and does nothing else.
2. If the locator was installed or updated since the last cycle (its APK path changed), or one of its permissions is
   not granted, it grants its permissions again.
3. If the locator is not running, it starts the location service idle, as after a boot.

A quiet cycle (everything granted and running) runs `pm path`, `dumpsys package` and `pidof`, and writes nothing.

## Contract with the locator

| | |
| --- | --- |
| Package | `com.jorge.locator` (`LOCATOR_PACKAGE` in `agent.conf`) |
| Permissions it grants | `ACCESS_FINE_LOCATION`, `ACCESS_COARSE_LOCATION`, `ACCESS_BACKGROUND_LOCATION`, `POST_NOTIFICATIONS`, `ACTIVITY_RECOGNITION` (#82): only those the installed locator declares |
| How it starts the service | `am start-foreground-service -n com.jorge.locator/.LocationService -a com.jorge.locator.action.BOOT`: idle, with no fix (ADR 0005) |
| What it reads | `pm path`, and from `dumpsys package com.jorge.locator` the permissions the locator declares and which are granted; nothing in the locator's storage |
| What it writes | Its own log, `/data/adb/atalaya/agent.log` (64 KiB, one rotated file): times and events, with no location, ids or keys |

**What it never does:**
- It never talks to the server, and holds no device key or certificate: anything to send goes through the locator
  (ADR 0003).
- It never captures or reads private content: no camera, microphone, screen, messages or traffic (SCOPE.md). The tests
  check that the module contains no network or capture commands.
- It never stops the locator.

**Only declared permissions count.** A locator that does not declare one of them yet (before #83, activity recognition)
gets the others. The missing one is neither granted nor counted as revoked, so a quiet cycle still writes nothing. If
the permission state cannot be read, the agent grants all five. Specification: `docs/specifications/agent-permissions/`.

**The permissions cannot be fixed by policy.** On the reference device, `pm set-permission-flags` refuses
`policy-fixed`; only a device owner (`DevicePolicyManager`) can set it. Instead, the agent grants a revoked permission
again within one cycle.

## Configuration

Optional: `/data/adb/atalaya/agent.conf`, root only (see `module/agent.conf.example`).
- It holds `KEY=value` lines: `LOCATOR_PACKAGE`, and `WATCH_INTERVAL` in seconds (at least 30).
- It is parsed, never run, and invalid values or unknown keys are ignored and logged.
- Nothing in it is secret, and no real configuration is kept in the repository.

## Layout

```text
module/
  module.prop          Magisk module identity (id atalaya-agent).
  customize.sh         Install hook: needs API 31+, sets file modes.
  service.sh           Magisk late_start service: starts the watchdog in the background.
  lib/agent.sh         The agent itself (POSIX sh; mksh on the device).
  agent.conf.example   Configuration template.
  META-INF/…           Standard Magisk installer stub.
build.sh               Builds dist/atalaya-agent-<version>.zip (unsigned, reproducible file order and times).
tests/run.sh           Behaviour tests with fake pm, am, pidof, getprop and dumpsys.
```

## Commands

From the repository root:

```sh
sh agent/tests/run.sh             # tests; also: busybox sh agent/tests/run.sh
shellcheck -x -s sh agent/build.sh agent/tests/run.sh agent/module/*.sh agent/module/lib/*.sh
agent/build.sh                    # → agent/dist/atalaya-agent-<version>.zip
```

## Install for development (not production)

```sh
adb push agent/dist/atalaya-agent-0.2.0.zip /data/local/tmp/
adb shell "su -c 'magisk --install-module /data/local/tmp/atalaya-agent-0.2.0.zip'"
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
6. `agent.log` contains no coordinates, device id, fingerprint or address.
