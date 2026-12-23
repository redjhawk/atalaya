# Technical specification: agent kiosk hardening

Functional: `functional.md` (`FR-AGENTKIOSK-001`–`022`). Shared contract with the locator: `contract.md`. Privileged
Magisk change: human review and per-command check on the XCover (Android 14) before merge. Test cases:
`docs/changes/2026-12-23-0804-issue-129-118-reforzar-el-kiosko-de-reloj-desde-e/testcases.md`.

## Tiers

| Tier | Change |
| --- | --- |
| `agent` | All the behaviour: new `agent/module/lib/kiosk.sh`, wiring in `agent.sh` and `service.sh`, tests, README. |
| `locator` | Small change that the contract needs, built as its own change: state file and home alias (`contract.md` 1, 2). |
| `server` | Not affected: the agent never talks to the server (ADR 0003). |
| Schema, migrations, API contract file | Not affected: no database, no HTTP. No data deletion: the agent only writes files in its own directory. |

## Design

### Module shape

`lib/kiosk.sh` (POSIX sh, sourced after `lib/agent.sh`; both by `service.sh` and by the tests) holds all kiosk code.
`run_agent` (in `agent.sh`) starts one extra background loop, `kiosk_loop`, after `wait_for_boot`; the existing 5-minute
`check_once` loop is untouched (`FR-AGENTKIOSK-018`, `-022`). The code must not contain the words the "never captures"
test greps (`audio`, `record`, `camera`, `sms`, `screencap`…) or any network command: name things "remember", "state",
"playing", not the forbidden words. The guard in `run.sh` is not relaxed.

### Clock and cadence

`KIOSK_TICK=1` (seconds). `kiosk_loop` does `kiosk_tick; sleep "$KIOSK_TICK"` for ever. One tick reads the state,
reconciles, and (when hardened) checks the foreground, so a state change is applied within one tick (≤ 10 s with a wide
margin, `FR-AGENTKIOSK-001`) and a foreground change is corrected within one tick (≤ 2 s, `FR-AGENTKIOSK-006`).
Every `KIOSK_MAINTAIN_TICKS = WATCH_INTERVAL / KIOSK_TICK` ticks the loop also runs `kiosk_maintain` (new apps, playback
ended: `FR-AGENTKIOSK-020`, `-021`), so the `WATCH_INTERVAL` setting governs it. `pm path` (locator installed) is
re-read every `KIOSK_INSTALL_TICKS=5` ticks and cached in `KIOSK_INSTALLED`, because `pm` starts a JVM; a locator removed
mid-lock is seen within 5 s.

Tests run no loop and wait no time: they call `kiosk_tick` n times; "t" is `n * KIOSK_TICK`. A test asserts that the
condition holds after ≤ 10 ticks (state) or ≤ 2 ticks (foreground).

### Single loop

`run_agent` starts `kiosk_loop &` and writes its pid to `$KIOSK_RUN_DIR/loop.pid` (default `/dev/atalaya`, a tmpfs
cleared at boot, so a stale pid is never reused; tests set it under `$WORK`). Before starting, it kills the pid in that
file if the process is alive (`kill -0`). Calls to `kiosk_tick` all happen in this one process, so there are no
concurrent writers of the state files.

### State source

`kiosk_state` prints `LOCKED`, `NORMAL` or `UNKNOWN`:

1. The locator is not installed (`KIOSK_INSTALLED` empty) → `NORMAL` (`FR-AGENTKIOSK-002`), whatever the file says.
2. Else `KIOSK_STATE_FILE` (default `/data/data/$LOCATOR_PACKAGE/files/kiosk-state`, contract 1) read with `cat`: exactly
   `LOCKED` or `NORMAL` → that; anything else or unreadable → `UNKNOWN`.

`kiosk_tick` maps `UNKNOWN`: if hardening is recorded as applied and fewer than `KIOSK_GRACE_TICKS=120` ticks have run
since the loop start, keep it as is (the locator is not up yet: `FR-AGENTKIOSK-014`); otherwise treat as `NORMAL`. The
grace stops a locator that never publishes the state (older build) from leaving the device locked.

### What is remembered (`FR-AGENTKIOSK-013`)

Directory `$ATALAYA_DIR/kiosk/` (root only, like the log; no secrets, no ids):

| File | Content |
| --- | --- |
| `applied` | exists = hardening applied (set at the start of an application, so an interrupted one is still restored) |
| `launcher` | package that held the home role before (may be empty = none) |
| `suspended` | the suspended-by-hardening set, one package per line; a line is removed when it is unsuspended |
| `skipped` | packages not to evaluate again during this application: suspended before hardening, found suspended at maintenance |
| `refused` | packages Android refused to suspend during this application |
| `done.home`, `done.bar` | the step is in effect (written on success, removed when undone) |
| `logged.<name>` | a failure line was already logged for this application (`FR-AGENTKIOSK-016`, `-017`) |

Restore deletes the whole directory content last, once nothing is left to undo.

### Commands (each to be proven on the XCover, Android 14)

| Purpose | Command | Notes |
| --- | --- | --- |
| Read the home holder | `cmd role get-role-holders --user 0 android.app.role.HOME` | one package or empty |
| Set home (kiosk / back) | `cmd role add-role-holder --user 0 android.app.role.HOME <pkg>`; with no real launcher recorded, `cmd role remove-role-holder --user 0 android.app.role.HOME $LOCATOR_PACKAGE` | role holder = explicit default, no chooser (`FR-AGENTKIOSK-003`, `-008`); needs contract 2 |
| Bar, quick settings, Recents | `cmd statusbar send-disable-flag expand-notifications quick-settings recents`, undone with `cmd statusbar send-disable-flag none` | **Open to prove on the device**: flag names and whether one call covers both. One call is one step (`bar`). The flags last until reboot; boot re-applies them. TC-032's separate "quick-settings command" is therefore the same `bar` step: the test fails that one command, and the cases for the home step and the bar step are the two variants. If the device needs a second command, it becomes a third step `quick` following the same pattern (a `done.quick` marker). |
| Icon apps | `cmd package query-activities --brief --user 0 -a android.intent.action.MAIN -c android.intent.category.LAUNCHER`; keep lines that are a component (`pkg/Class`, no spaces), strip to `pkg`, `sort -u` | priority lines and the count line have spaces and are dropped; icon-less packages never appear |
| Suspend / unsuspend | `pm suspend --user 0 <pkg>` / `pm unsuspend --user 0 <pkg>` | success = exit 0 **and** output contains `new suspended state: true`; otherwise refused. One call per package, packages read line by line (no word splitting) |
| Already suspended | `dumpsys package <pkg>`, line with `suspended=true` | only for packages not yet in `suspended`, `skipped` or `refused` |
| Playing | `dumpsys media_session`, read line by line: remember the last `package=<pkg>`; a following `state=PlaybackState {state=3` marks it playing | the only source of playback; state 3 = playing |
| Foreground | `dumpsys activity activities`, first `topResumedActivity=` line, component `pkg/Class` | empty (screen off) = no action |
| Return kiosk | `am start -n $LOCATOR_PACKAGE/com.jorge.locator.kiosk.ClockLockActivity` | contract 3 |

No `awk` (not in Android's toybox): parsing is `sed`, `grep`, `case` and `while read`. No `settings` or `wm` command is
needed.

### Minimum list (`FR-AGENTKIOSK-005`)

Resolved at each application and maintenance, never hard-coded to one vendor: `$LOCATOR_PACKAGE`; the phone app
(`cmd role get-role-holders --user 0 android.app.role.DIALER`); the emergency app (`... android.app.role.EMERGENCY`);
the clock (`cmd package resolve-activity --brief --user 0 -a android.intent.action.SHOW_ALARMS`, package part, ignoring
the system chooser `android`); plus the optional `agent.conf` key `KIOSK_KEEP` (space-separated package names, validated
like `LOCATOR_PACKAGE`, parsed not sourced) for a vendor where discovery fails. Suspension candidates are
`icon apps − minimum list − playing − skipped − refused − already suspended`; an icon app not installed is simply absent.

### Allowed foreground (`FR-AGENTKIOSK-006`, `-007`)

`kiosk_allowed <pkg/Class>` is true for: the kiosk component or its alias (contract 3); package `com.android.systemui`
(lock screen, power menu); the emergency app package; or a class whose last segment is in `KIOSK_ALLOWED_SCREENS`
(default `InCallActivity AlarmAlert AlarmActivity EmergencyDialer EmergencyDialerActivity`; the call, alarm and
emergency-dialer screens, whatever the package; `agent.conf` key of the same name may replace it). The normal dialer
(`DialtactsActivity`) and every other app are not allowed. With state `NORMAL` or hardening not applied the check does
not run (`FR-AGENTKIOSK-011`). Return is `am start` of the kiosk, silent in the log. The agent never touches the
emergency call, SOS, volume or power keys, and never suspends the clock, phone or emergency apps (`FR-AGENTKIOSK-007`).

### Algorithm

`kiosk_tick`:

1. Refresh `KIOSK_INSTALLED` every `KIOSK_INSTALL_TICKS`; `state=$(kiosk_state)`; `UNKNOWN` per "State source".
2. `LOCKED` and not applied → `kiosk_apply`. `LOCKED` and applied → `kiosk_steps` (retry the missing steps only), then
   foreground check.
3. `NORMAL` and applied → `kiosk_restore`. `NORMAL` and not applied → nothing (no command, no log:
   `FR-AGENTKIOSK-015`).

`kiosk_apply`: create `applied`; write `launcher` from the holder read; build the minimum list, playing set and
candidates; for each candidate not already suspended run `pm suspend`: success → append to `suspended`; refused → append
to `refused`; already suspended → `skipped`. Run `kiosk_steps` (`home`, `bar`: skip a step whose `done.*` exists; run it;
on success create the marker; on failure log `kiosk: step <home|bar> failed` once per application via `logged.<step>`).
One line `kiosk hardening applied`; if `refused` is not empty, one line `kiosk: some packages cannot be suspended` (no
names). Refused packages are never retried in this application (`FR-AGENTKIOSK-016`).

`kiosk_boot` (once, at loop start, `FR-AGENTKIOSK-014`): if `applied` exists, delete the `done.*` markers and re-run
`kiosk_steps` and `pm suspend` for each line of `suspended`, with no re-snapshot (the recorded `launcher` is kept), and
log nothing unless a step fails. This does not wait for the locator state. If `applied` does not exist, nothing.

`kiosk_restore`: for each marker present, undo (`home`: add-role-holder of `launcher`, or remove the locator's holder
when empty; `bar`: `send-disable-flag none`) and delete the marker on success; `pm unsuspend` each package of
`suspended` and drop the line on success. A failure logs `kiosk: restore step failed` once (`logged.restore`) and is
retried on the next tick while `NORMAL`; a retry never runs a hardening step (`FR-AGENTKIOSK-016`). When no marker and no
line remain: delete the directory content, log `kiosk hardening removed`. The package that was already suspended before
is in `skipped`, not in `suspended`, so it is never unsuspended (`FR-AGENTKIOSK-010`, `-012`).

`kiosk_maintain` (only when applied and the state is `LOCKED`): recompute the candidates as above and suspend those new.
A playing app is neither in `suspended` nor in `skipped`, so the cycle in which it stops playing suspends it
(`FR-AGENTKIOSK-020`); a newly installed icon app is suspended the same way (`FR-AGENTKIOSK-021`); an app that comes to
play later is not unsuspended. It adds log lines only for a new refusal not yet logged.

### Logging (`FR-AGENTKIOSK-017`)

Lines are only: `kiosk hardening applied`, `kiosk hardening removed`, `kiosk: step <home|bar> failed`,
`kiosk: restore step failed`, `kiosk: some packages cannot be suspended`, through the existing `log`. Never a package
name, id, fingerprint or location. A tick without change or new failure writes nothing, including foreground checks.

### Concurrency and failure

One loop process; the state files are written only by it and read after restart. A kill in the middle of an application
leaves `applied` and partial `suspended`; the next start finishes through `kiosk_boot` or restores. `kiosk_loop` never
exits on a command failure (`|| :` after each step; no `set -e`). `cmd`, `pm` and `dumpsys` failures never block the
existing watchdog.

### Compatibility

`agent.conf` gains optional `KIOSK_KEEP` and `KIOSK_ALLOWED_SCREENS`; unknown-key handling is unchanged, and an old
config keeps working. The locator must publish the file (contract 1) and the alias (contract 2); until both are
installed the agent does nothing and the existing behaviour is unchanged. Rollback: remove the module; the next boot
leaves a hardened device only if it was hardened, in which case `touch /data/adb/modules/atalaya-agent/disable`, reboot
and `cmd role add-role-holder --user 0 android.app.role.HOME <launcher>`, `pm unsuspend` and
`cmd statusbar send-disable-flag none` by hand (in the README). Data at risk: none of the user's; the device state is
restored from the files above.

## Files to change

| File | Change |
| --- | --- |
| `agent/module/lib/kiosk.sh` | New: everything above. |
| `agent/module/lib/agent.sh` | `run_agent`: source nothing new; start `kiosk_loop` after `wait_for_boot` (single-loop guard); `load_config` accepts `KIOSK_KEEP` and `KIOSK_ALLOWED_SCREENS`. Header comment names the kiosk duty. |
| `agent/module/service.sh` | Source `lib/kiosk.sh` after `lib/agent.sh`. |
| `agent/module/agent.conf.example` | The two optional keys, commented. |
| `agent/module/module.prop` | `version=0.4.0`, `versionCode=4`. |
| `agent/build.sh` | Only if it lists files explicitly (check; include `lib/kiosk.sh`). |
| `agent/README.md` | Contract table (what it reads: also `kiosk-state`; what it writes: `kiosk/`), a "Kiosk hardening" section (FR-AGENTKIOSK-019 items), new manual checklist items, layout list, manual rollback. |
| `agent/tests/run.sh` | New fakes and tests below. |
| `apps/locator/app/src/main/AndroidManifest.xml`, `.../kiosk/Stores.kt` (`KioskStateStore`), `.../kiosk/KioskController.kt`, `.../LocatorApplication.kt`, locator tests | **Locator change, separate**, written against `contract.md` 1 and 2 only. Not built by the agent change. |

Manual follow-up (outside the editable paths of the code stages): none required beyond the paths above; the owner proves
each command on the XCover (`FR-AGENTKIOSK-019`, TC-043), including the open `statusbar` flags.

## Test design (`agent/tests/run.sh`)

Existing fakes (`pm`, `am`, `pidof`, `getprop`, `dumpsys`) are extended and `cmd` is new; state lives in files under
`$WORK/dev/`: `home` (holder), `bar` (flags), `apps` (icon apps), `pkgs` (installed with and without icon), `suspended`,
`playing`, `fg` (foreground component), `roles`, `locator-state` (the contract file, with `KIOSK_STATE_FILE` pointed at
it), `refuse-suspend`, `fail-<step>`. Existing tests keep their expected calls (TC-038): the fakes answer as before for
the commands they already know, and `kiosk_tick` is never called by them. `snapshot` prints the fake device state; "restored"
means `snapshot` equals the one taken before. New commands are added to `PATH` fakes only.

| TC | Test (section in `agent/tests/run.sh`) |
| --- | --- |
| TC-001, 002, 003, 004, 042 | `# ---- kiosk: apply ----` |
| TC-005, 006, 009, 010, 034 | `# ---- kiosk: restore ----` |
| TC-007, 008, 015, 016, 033, 036, 040 | `# ---- kiosk: cadence and quiet cycles ----` (tick counts; one loop via the pid file under `$KIOSK_RUN_DIR`) |
| TC-011, 012, 013, 014, 017, 018, 022 | `# ---- kiosk: foreground ----` (table-driven over components) |
| TC-019, 020, 021, 023, 024, 025 | `# ---- kiosk: playback and new apps ----` (`kiosk_maintain`) |
| TC-026, 027, 028, 029, 030 | `# ---- kiosk: boot ----` (fresh shell sourcing the scripts again, same `$ATALAYA_DIR`) |
| TC-031, 032, 035 | `# ---- kiosk: failures and log ----` |
| TC-037, 038, 039 | `# ---- kiosk: scope and regression ----` (the two existing greps stay as they are; 039 sets `WATCH_INTERVAL` and counts `KIOSK_MAINTAIN_TICKS`) |
| TC-041 | `# ---- kiosk: documentation ----` (`grep -c` for each section heading and checklist phrase in `agent/README.md`) |
| TC-043 | Manual, `agent/README.md` checklist. |

## Technical IDs

| TS | Covers | Summary |
| --- | --- | --- |
| TS-AGENTKIOSK-001 | FR-001, 002, 022 | `kiosk_loop` / `kiosk_tick` at `KIOSK_TICK`, state source, single loop, install check, `WATCH_INTERVAL` governs maintenance only. |
| TS-AGENTKIOSK-002 | FR-003, 004, 008, 009, 011, 012 | Steps `home` (role holder) and `bar` (disable flags), their undo, markers. |
| TS-AGENTKIOSK-003 | FR-005, 010, 016, 020, 021 | Icon-app discovery, minimum list, playing set, suspend/unsuspend, `suspended`/`skipped`/`refused`, `kiosk_maintain`. |
| TS-AGENTKIOSK-004 | FR-006, 007 | Foreground parse, `kiosk_allowed`, return of the kiosk. |
| TS-AGENTKIOSK-005 | FR-013, 014, 015 | `$ATALAYA_DIR/kiosk/` files, `kiosk_boot`, start-up grace. |
| TS-AGENTKIOSK-006 | FR-016, 017 | Failure handling, one line per failure per application, retries, log text. |
| TS-AGENTKIOSK-007 | FR-018, 019 | No network or capture words, existing behaviour intact, README and checklist. |
| TS-AGENTKIOSK-008 | FR-001, 003, 013 (cross-component) | `contract.md`: state file and home alias. |

## Risks

- **Open device facts** (the owner proves them on the XCover before merging): the `cmd statusbar send-disable-flag`
  flag names, whether one call covers the notification shade and quick settings, the `pm suspend` refusal output, the
  `dumpsys media_session` and `topResumedActivity` formats, the roles of the Samsung phone, clock and emergency apps
  (otherwise `KIOSK_KEEP`), and whether a home started through the alias reuses the existing `singleInstance` kiosk.
- A wrong minimum list on another vendor suspends the phone or clock; `KIOSK_KEEP` is the guard, and the README says to
  check it first.
- Reading `/data/data/<locator>/files/kiosk-state` is the only read in the locator's storage; it holds one word.
- No refactoring of existing code beyond the wiring in `run_agent`.
