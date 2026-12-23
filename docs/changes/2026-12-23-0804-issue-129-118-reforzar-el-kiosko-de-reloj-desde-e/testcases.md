# Test cases: agent kiosk hardening (#129)

All automated cases live in `agent/tests/run.sh` (level: **integration**, the real scripts under `agent/module/` against
fake Android commands in `PATH` that record every call in `$WORK/calls` and keep device state in files: home launcher,
status bar / quick settings flags, installed packages with and without launcher icon, suspended packages, media
sessions, foreground screen, locator installed or not). The test clock is simulated; no case waits real time.
"Kiosk state" is set through whatever mechanism the technical specification fixes. Package names are fake
(`com.example.*`). Assertions are on the final fake-device state (literal expected sets) and on the calls and log file.

Base fixture (**F**): locator installed; real launcher `com.example.launcher`; icon apps `com.example.browser`,
`com.example.chat`, `com.example.music`, `com.example.dialer` (phone app), `com.example.clock`,
`com.example.emergency`, `com.example.locator`; system packages without icon `com.example.gms`, `com.example.sysui`;
nothing suspended; status bar and quick settings enabled; nothing playing; kiosk state `NORMAL`.

## Cases

| TC | Covers | Level | Given / When / Then | Corner cases |
|---|---|---|---|---|
| TC-001 | FR-AGENTKIOSK-001, 003, 004, 005, 012 (precond.); UC-001 | integration | Given F. When the state becomes `LOCKED` and the agent runs. Then home is the locator's kiosk activity (home choice cleared of other launchers), status bar and quick settings are disabled, and the suspended set is exactly `{browser, chat, music}` (all icon apps minus the minimum list `emergency, clock, dialer, locator`). | Empty minimum-list overlap: an icon app absent from the device is ignored. |
| TC-002 | FR-AGENTKIOSK-005; UC-001 | integration | Given F with `com.example.gms` and `com.example.sysui` (no icon). When hardening is applied. Then neither appears in any `pm suspend` call and neither is suspended. | Icon-less packages never touched. |
| TC-003 | FR-AGENTKIOSK-005; UC-001 | integration | Given F where every icon app is in the minimum list (or playing/refused). When hardening is applied. Then no `pm suspend` is issued and home, status bar and quick settings are still set. | Nothing to suspend; rest still applied. |
| TC-004 | FR-AGENTKIOSK-005, 010; UC-001, 002 | integration | Given F with `com.example.chat` already suspended before. When `LOCKED` is applied. Then the remembered "suspended by hardening" set is `{browser, music}` (not `chat`) and `chat` gets no `pm suspend` call. | Previously suspended package excluded. |
| TC-005 | FR-AGENTKIOSK-002, 008, 009, 010, 011, 012; UC-002 | integration | Given TC-004 state applied. When the state becomes `NORMAL`. Then home is `com.example.launcher` again, status bar and quick settings are enabled, `browser` and `music` are unsuspended, `chat` is still suspended, and the whole fake device state equals the snapshot taken before hardening. | Pre-suspended package stays suspended. |
| TC-006 | FR-AGENTKIOSK-008, 012; UC-002 | integration | Given the real launcher was not the platform default but a user-chosen one (`com.example.launcher`) and hardening applied. When `NORMAL`. Then the home choice is `com.example.launcher` exactly, with no chooser prompt state left (default set). | Restores the recorded launcher, not a guessed one. |
| TC-007 | FR-AGENTKIOSK-001; UC-001, 002 | integration | Given hardening applied and state still `LOCKED`. When the agent runs again (several cycles). Then `$WORK/calls` gains no mutating call (`pm suspend`, `settings`, home change, status-bar change) and the log gains no line. Same for repeated `NORMAL` with hardening not applied. | Repeated state; no log noise. |
| TC-008 | FR-AGENTKIOSK-001; UC-001, 002 | integration | Given F and a simulated clock. When the state flips to `LOCKED` at t=0, the fast loop runs. Then hardening is complete at t ≤ 10 s of simulated time, without the 5-minute watchdog cycle. Same for flipping to `NORMAL` (restored at t ≤ 10 s). | Boundary 10 s; independent of `WATCH_INTERVAL`. |
| TC-009 | FR-AGENTKIOSK-002; UC-002 | integration | Given hardening applied and the locator package then removed. When the agent runs. Then hardening is removed (state equals pre-hardening snapshot). | Locator uninstalled mid-lock. |
| TC-010 | FR-AGENTKIOSK-002; UC-001 | integration | Given the locator is not installed and any kiosk state value left over. When the agent runs. Then no hardening call is issued and nothing is suspended. | Never suspended without kiosk. |
| TC-011 | FR-AGENTKIOSK-006; UC-003 | integration | Given hardening applied. When the foreground screen is `com.example.browser` (not allowed). Then the agent starts the kiosk activity (call recorded) and the foreground becomes the kiosk. | Other app. |
| TC-012 | FR-AGENTKIOSK-006; UC-003 | integration | Given hardening applied. When the foreground is the normal dialer screen of `com.example.dialer`. Then the kiosk is returned. | Normal dialer not allowed (no non-emergency outgoing calls). |
| TC-013 | FR-AGENTKIOSK-006, 007; UC-003 | integration | Given hardening applied. For each foreground in {kiosk, Android lock screen, power menu, emergency dialer, clock alarm screen, incoming-call screen, in-call screen}. Then no kiosk-return call is issued for any of them. | One case per allowed screen (table-driven). |
| TC-014 | FR-AGENTKIOSK-006, 007; UC-003 | integration | Given an alarm screen or call screen was foreground and then finishes with the foreground falling to a non-allowed screen. When the agent checks. Then the kiosk is returned. | Return after alarm/call ends. |
| TC-015 | FR-AGENTKIOSK-006, 022; UC-003 | integration | Given hardening applied, simulated clock. When a non-allowed screen comes to front at t=0. Then the kiosk is back at t ≤ 2 s without waiting the 5-minute cycle. | Boundary 2 s. |
| TC-016 | FR-AGENTKIOSK-011; UC-003 | integration | Given state `NORMAL` (never hardened, and just after restore). When any app, including the dialer, is foreground. Then no kiosk-return call is ever issued. | NORMAL never returns kiosk. |
| TC-017 | FR-AGENTKIOSK-006, 017; UC-003 | integration | Given hardening applied, kiosk in front. When many foreground checks run with no change. Then the log file is unchanged and no mutating call is made. | Foreground check is silent. |
| TC-018 | FR-AGENTKIOSK-007; UC-003 | integration | Given hardening applied. Then no call disables or alters the emergency dialer, volume/power keys, emergency SOS, the clock/alarm package or the phone app (none suspended; no call touching the emergency-SOS or key settings). | Negative assertion on recorded calls. |
| TC-019 | FR-AGENTKIOSK-020; UC-004 | integration | Given F with a `com.example.music` media session in playing state. When `LOCKED` is applied. Then `music` is not suspended and not in the remembered suspended set; `browser` and `chat` are. The media state is read via `dumpsys media_session` only. | Playing at apply time. |
| TC-020 | FR-AGENTKIOSK-020; UC-004 | integration | Given TC-019 and the session still playing at the next watchdog cycle. Then `music` is still not suspended. | Keeps playing. |
| TC-021 | FR-AGENTKIOSK-020, 010; UC-004, 002 | integration | Given TC-019 and the session moves to paused (also stopped, or removed). When the next watchdog cycle runs. Then `music` is suspended and is in the remembered set; on `NORMAL` it is unsuspended. | Pause / stop / end variants. |
| TC-022 | FR-AGENTKIOSK-020, 006; UC-004 | integration | Given `music` playing and not suspended under hardening. When the `music` app screen is foreground. Then the kiosk is returned. | Playing app's screen not allowed. |
| TC-023 | FR-AGENTKIOSK-020, 010; UC-004 | integration | Given `music` is playing when hardening is lifted to `NORMAL`. Then it is never unsuspended spuriously (no `pm unsuspend` for a package not suspended by hardening). | Not in remembered set. |
| TC-024 | FR-AGENTKIOSK-021; UC-004 | integration | Given hardening applied. When icon app `com.example.newapp` is installed and the next watchdog cycle runs. Then it is suspended and added to the remembered set; on `NORMAL` it is unsuspended. | New app. |
| TC-025 | FR-AGENTKIOSK-021, 005; UC-004 | integration | Given hardening applied. When an icon-less package is installed, and when a minimum-list package is updated, and the cycle runs. Then neither is suspended. | New app excluded by same rules. |
| TC-026 | FR-AGENTKIOSK-013; UC-001, 005 | integration | Given hardening applied. Then files in the agent's own directory (under `$WORK` module dir) record applied=yes, the real launcher `com.example.launcher`, and the suspended-by-hardening set; a new agent process (fresh shell, same directory) reads them back. Given restored, the record says not applied. | Persistence across restart; cleared on restore. |
| TC-027 | FR-AGENTKIOSK-014; UC-005 | integration | Given hardening applied, then the device "reboots" (fake device state reset to boot defaults: default launcher home, bar enabled, nothing suspended; agent files kept) and the locator's state is not yet readable. When `service.sh` starts. Then hardening is re-applied at t ≤ 10 s from agent start with the recorded launcher/set, without waiting for the locator. | Locator not yet up. |
| TC-028 | FR-AGENTKIOSK-014, 008–012; UC-005 | integration | Given TC-027 and then the locator reports `NORMAL`. When the agent follows the state. Then it removes hardening using the recorded launcher and recorded suspended set, ending with the pre-hardening device state; a package suspended before is not unsuspended. | Reboot after the window. |
| TC-029 | FR-AGENTKIOSK-014; UC-005 | integration | Given TC-027 and the locator reports `LOCKED`. Then hardening stays applied and no extra mutating calls are made beyond the re-application. | Reboot inside the window. |
| TC-030 | FR-AGENTKIOSK-015; UC-005 | integration | Given hardening not recorded and a reboot. When `service.sh` starts and the state is `NORMAL`. Then `$WORK/calls` has no hardening call; when the state later becomes `LOCKED`, hardening is applied. | Nothing changed until LOCKED. |
| TC-031 | FR-AGENTKIOSK-016; UC-006 | integration | Given `pm suspend` of `com.example.chat` is refused by the fake (non-zero exit / "not suspended"). When `LOCKED` is applied. Then `chat` is not suspended, not in the remembered set, the others are suspended, the log has exactly one line about refused packages and it does not contain `com.example.chat`; further cycles do not retry `chat` (call count for it stays 1) and add no log lines; a new application of hardening logs one line again. | Refusal logged once per application. |
| TC-032 | FR-AGENTKIOSK-016; UC-006 | integration | Given the status-bar disable command fails (and separately the home-setting command, and the quick-settings command). When `LOCKED` is applied. Then the remaining steps are applied, one log line is added for the failure, and the next cycle retries only the failed step; once it succeeds hardening is complete with no further log lines. | Each failing command; retry while LOCKED. |
| TC-033 | FR-AGENTKIOSK-016; UC-006 | integration | Given a failing step and the state turns `NORMAL` before it succeeds. Then no retry of the hardening step occurs and restoration completes. | Retry stops when not LOCKED. |
| TC-034 | FR-AGENTKIOSK-016, 012; UC-002, 006 | integration | Given a restoration command fails (e.g. `pm unsuspend` of one package). When `NORMAL` is applied. Then the other restoration steps complete, one log line is added, and the failed one is retried on the next cycle until it works. | Restore failure. |
| TC-035 | FR-AGENTKIOSK-017; UC-006 | integration | Given a full apply and a full restore with fake ids, a fake fingerprint, a fake coordinate and fake package names in the device. Then the log has one timestamped line for the application and one for the removal, and `grep` finds none of the fake ids, fingerprint, coordinates, package names or the app list in the log. | Log privacy. |
| TC-036 | FR-AGENTKIOSK-017; UC-006 | integration | Given hardening applied with no failures. When 10 cycles (state checks and foreground checks) run with no change. Then the log file is byte-identical to before the cycles. | Quiet cycles. |
| TC-037 | FR-AGENTKIOSK-018; UC-007 | integration | Given hardening applied and removed. Then the recorded calls contain no `am force-stop`/`pm disable` of the locator, no network command, and the existing "module never captures / no network" greps over `agent/module` still pass unchanged (words like `audio`, `record` are not introduced). | Existing guard not relaxed. |
| TC-038 | FR-AGENTKIOSK-018; UC-007 | integration | Given the existing permission-grant, reinstall and locator-start tests. When run with the new code present and hardening applied. Then they pass with the same expected calls as before. | Regression. |
| TC-039 | FR-AGENTKIOSK-022; UC-007 | integration | Given `WATCH_INTERVAL` set to a custom value. When time advances. Then the existing watchdog work (locator alive, permissions) runs every `WATCH_INTERVAL` and not at the fast kiosk cadence; the kiosk work runs at the fast cadence. | Interval configurable. |
| TC-040 | FR-AGENTKIOSK-001, 022; UC-001 | integration | Given the fast kiosk loop is running. When the watchdog is stopped/restarted by `service.sh`. Then only one kiosk loop runs (no duplicate calls per tick). | No duplicate loops. |
| TC-041 | FR-AGENTKIOSK-019; UC-007 | static (grep over docs in `run.sh`) | Given `agent/README.md`. Then it contains sections naming: apply/remove with the 10 s and 2 s deadlines, what hardening does, the suspended apps, the minimum list, the allowed foreground screens, playback handling via `dumpsys media_session`, what is remembered for boot, restoration, and the manual checklist items (Home/Recents/notification shade, suspended app not opening, normal dialer returns kiosk, emergency call/alarm/incoming call, music keeps playing then app suspended after pause, restore on `NORMAL`, reboot inside and outside a window). | Each checklist item present. |
| TC-042 | FR-AGENTKIOSK-005, 016; UC-001, 006 | integration | Given an icon app list containing a package name with unusual characters (dots, digits, dollar-free). When hardening is applied. Then each package is suspended with exactly one `pm suspend` call and word-splitting does not merge names. | Robust parsing. |
| TC-043 | all FR-AGENTKIOSK-001–022; UC-007 | manual on the reference device (documented in `agent/README.md`, FR-AGENTKIOSK-019) | Given the XCover with Android 14 and the module installed. When the operator runs the checklist. Then each item passes and any failing command blocks the merge, recorded in the issue. | Not automated: no device in CI. |

## Coverage by requirement

| FR | Cases |
|---|---|
| FR-AGENTKIOSK-001 | TC-007, TC-008, TC-040 (TC-001, TC-005) |
| FR-AGENTKIOSK-002 | TC-005, TC-009, TC-010 |
| FR-AGENTKIOSK-003 | TC-001 |
| FR-AGENTKIOSK-004 | TC-001 |
| FR-AGENTKIOSK-005 | TC-001, TC-002, TC-003, TC-004, TC-025, TC-042 |
| FR-AGENTKIOSK-006 | TC-011, TC-012, TC-013, TC-014, TC-015, TC-017, TC-022 |
| FR-AGENTKIOSK-007 | TC-013, TC-014, TC-018 |
| FR-AGENTKIOSK-008 | TC-005, TC-006, TC-028 |
| FR-AGENTKIOSK-009 | TC-005, TC-028 |
| FR-AGENTKIOSK-010 | TC-004, TC-005, TC-021, TC-023, TC-028 |
| FR-AGENTKIOSK-011 | TC-005, TC-016 |
| FR-AGENTKIOSK-012 | TC-005, TC-006, TC-028, TC-034 |
| FR-AGENTKIOSK-013 | TC-026 |
| FR-AGENTKIOSK-014 | TC-027, TC-028, TC-029 |
| FR-AGENTKIOSK-015 | TC-030 |
| FR-AGENTKIOSK-016 | TC-031, TC-032, TC-033, TC-034, TC-042 |
| FR-AGENTKIOSK-017 | TC-017, TC-035, TC-036 |
| FR-AGENTKIOSK-018 | TC-037, TC-038 |
| FR-AGENTKIOSK-019 | TC-041, TC-043 |
| FR-AGENTKIOSK-020 | TC-019, TC-020, TC-021, TC-022, TC-023 |
| FR-AGENTKIOSK-021 | TC-024, TC-025 |
| FR-AGENTKIOSK-022 | TC-015, TC-039, TC-040 |

## Use-case coverage

UC-AGENTKIOSK-001: TC-001–004, 007, 008. UC-002: TC-005, 006, 009, 034. UC-003: TC-011–018. UC-004: TC-019–025.
UC-005: TC-026–030. UC-006: TC-031–036. UC-007: TC-037–039, 041, 043.
