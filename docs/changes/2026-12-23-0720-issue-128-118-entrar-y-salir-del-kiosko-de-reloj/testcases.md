# Test cases: clock kiosk in the locator (#128)

Component: `locator` (JVM unit tests, `apps/locator/app/src/test/`). Fakes: clock and time zone, kiosk surface (records
visibility, can refuse to show), alarm scheduler, battery, local HTTP/WebSocket server (MockWebServer), temporary private
storage. "Integration" = the real kiosk controller, schedule store, command handler and HTTP client against the local
server and the fake surface. Android-only behaviour that no JVM test can see (FR-KIOSK-001, 004 to 007, 027, 028) is
proved by the manifest/layout checks below plus the manual checklist of FR-KIOSK-030. All ids, fingerprints and schedules
are obviously fake (`device-test-1`, `cmd-1`).

Schedule shorthand: `S(days, start, end)` is `{"days": [...], "start", "end", "enabled": true}`.

| TC | Covers | Level | Given / When / Then | Corner cases |
|---|---|---|---|---|
| TC-001 | FR-KIOSK-008, 014; UC-KIOSK-002 | integration | Given stored `S(mon, 10:00, 11:00)`, no order, local server stopped, no connection. When the fake clock moves to Mon 09:59, 10:00, 11:00. Then the surface is hidden, visible, hidden; the server received 0 requests. | End not included; no network |
| TC-002 | FR-KIOSK-011; UC-KIOSK-002 | integration | Given `S(mon, 22:00, 07:00)`. When clock is Mon 21:59, Mon 22:00, Tue 06:59, Tue 07:00, Tue 22:00. Then hidden, visible, visible, hidden, hidden (Tue not in `days`). | Crossing midnight; day not listed |
| TC-003 | FR-KIOSK-015 | unit | Given `S(mon, 22:00, 07:00)` and `S(tue, 06:00, 08:00)`. When evaluating Tue 06:59, 07:00, 07:59, 08:00. Then visible, visible, visible, hidden. | Overlap; intermediate change does not exit |
| TC-004 | FR-KIOSK-010, 009 | unit | Given only `S(mon, 10:00, 11:00)` with `enabled:false`; separately Given empty stored set; separately never fetched. When clock is Mon 10:30 and the next change is computed. Then state is NORMAL and no change is scheduled in all three. | Disabled; empty; absent |
| TC-005 | FR-KIOSK-013; UC-KIOSK-002 | unit | Given zone `Europe/Madrid`, `S(sun, 02:30, 04:00)`. When evaluating the spring-forward day (02:30 does not exist) and the autumn day with 02:30 twice. Then spring: LOCKED from the jump instant (03:00 local); autumn: LOCKED from the first 02:30, not the second. | DST gap and overlap |
| TC-006 | FR-KIOSK-014; UC-KIOSK-002 | unit | Given stored schedules and an alarm scheduler fake. When the controller applies a state. Then exactly one exact, idle-allowed alarm is set at the next change instant (e.g. Mon 11:00 local); when it fires and the clock is at that instant, the surface follows within the 1-minute bound. | Doze (uses allow-while-idle alarm); alarm re-armed after each change |
| TC-007 | FR-KIOSK-014, 026; UC-KIOSK-002, 008 | unit | Given exact-alarm permission is denied by the fake scheduler. When the next change is armed. Then a fallback (inexact) alarm is set and the change is still applied when it fires. | Without `SCHEDULE_EXACT_ALARM` |
| TC-008 | FR-KIOSK-014, 019; UC-KIOSK-002 | integration | Given a `LOCK` in force at Mon 15:00 and `S(mon, 22:00, 07:00)`. When the clock reaches Mon 22:00. Then the order is ended and the kiosk stays visible by the schedule. | Order ends at the change |
| TC-009 | FR-KIOSK-016; UC-KIOSK-003 | integration | Given `S(daily, 22:00, 07:00)`, zone `Europe/Madrid`, instant 21:30 local, no order. When the zone becomes `Atlantic/Azores` (20:30). Then hidden and unchanged. When instead it becomes `Europe/Athens` (22:30). Then visible within 1 minute. | Zone broadcast |
| TC-010 | FR-KIOSK-016; UC-KIOSK-003 | integration | Given the same schedule and a `UNLOCK` received at 21:00 Madrid time with the device at 22:30 local. When the clock is set forward past 22:00 local (change between receipt and now). Then the order is ended and the kiosk is visible. When the clock is set so no change lies between receipt and now. Then the order stays. | Time-set broadcast; order ends only with a change in between |
| TC-011 | FR-KIOSK-016; UC-KIOSK-003 | unit | Given zone change `Madrid` to `Athens`. When the controller reacts. Then the next alarm is re-armed at the next change computed with the new zone (e.g. 07:00 Athens, not 07:00 Madrid). | Next change recomputed |
| TC-012 | FR-KIOSK-017, 018; UC-KIOSK-004 | integration | Given hidden kiosk at Mon 16:00, WebSocket command connection open. When server sends `LOCK` `{id: cmd-1, reason: manual}`. Then the surface is visible and the server receives ack `ok` for `cmd-1` over the WebSocket. When server then sends `UNLOCK` `cmd-2` `manual`. Then hidden and ack `ok` for `cmd-2`. | LOCK then UNLOCK leaves hidden |
| TC-013 | FR-KIOSK-017; UC-KIOSK-004 | unit | Given each `reason` (`schedule`, `manual`) for `LOCK` and `UNLOCK`. When applied. Then the effect is identical (LOCK shows, UNLOCK hides). | Both reasons |
| TC-014 | FR-KIOSK-017, 005; UC-KIOSK-004 | unit | Given kiosk already visible. When `LOCK` arrives. Then it stays visible and the surface records one show (no second instance). Given hidden: `UNLOCK` changes nothing visible. | Idempotent show/hide |
| TC-015 | FR-KIOSK-018; UC-KIOSK-004 | integration | Given no WebSocket (closed), pending commands fetched over HTTP. When `LOCK` `cmd-3` is applied. Then the ack goes by HTTP `POST` with `ok` for `cmd-3`. | Ack by HTTP fallback |
| TC-016 | FR-KIOSK-018, 012; UC-KIOSK-004 | integration | Given the fake surface refuses to show (no overlay permission). When `LOCK` `cmd-4` arrives. Then ack is `error`, and the order in force is still `LOCK`; when the surface is later allowed and the controller re-applies (alarm or start), the kiosk shows. | Refusal; retry on re-application |
| TC-017 | FR-KIOSK-019; UC-KIOSK-004 | integration | Given `S(daily, 22:00, 07:00)`. When `UNLOCK` at 23:00. Then hidden; at 07:00 nothing visible changes; at the next 22:00 visible. When `LOCK` at 15:00. Then visible until 22:00 and still visible through 07:00. | Manual over schedule both ways |
| TC-018 | FR-KIOSK-020; UC-KIOSK-004 | integration | Given `LOCK` `cmd-1` already applied and acked. When the same `id` arrives again (WebSocket, then pending list). Then the surface records no additional change and the same `ok` ack is sent again. | Duplicate id |
| TC-019 | FR-KIOSK-020; UC-KIOSK-004 | unit | Given `LOCK` in force. When `UNLOCK` arrives, then `LOCK` again. Then each replaces the order in force; the final state is LOCKED. | Replacement both ways |
| TC-020 | FR-KIOSK-021; UC-KIOSK-005 | integration | Given `LOCK` received Mon 15:00 with `S(daily, 22:00, 07:00)`, then locator recreated at Mon 18:00 (no change between). Then the order is restored and kiosk visible. | Process death / reboot |
| TC-021 | FR-KIOSK-021; UC-KIOSK-005 | integration | Given `UNLOCK` received Mon 21:00, locator recreated at Mon 23:00 (22:00 change in between). Then the order is dropped and the kiosk is visible by the schedule. | Order dropped on stale |
| TC-022 | FR-KIOSK-022; UC-KIOSK-006 | integration | Given stored `S(mon, 10:00, 11:00)` and clock Mon 10:30; local server holds its response (delayed). When the service starts. Then the surface is visible before the server answers; when the server answers `200` with `S(mon, 12:00, 13:00)`, then the set is stored and the kiosk is hidden. | Applies before network; replaced after 200 |
| TC-023 | FR-KIOSK-022, 025; UC-KIOSK-006 | integration | Given stored schedules and, in turn, no network, device not registered, and server answering `404`/`500`. When the service starts. Then the stored schedules stay in force, are unchanged on disk, and nothing user visible reports an error. | Offline, unregistered, non-200 |
| TC-024 | FR-KIOSK-022; UC-KIOSK-006 | integration | Given a request on start. When captured by the server. Then the path is `GET /lock-schedules/device-test-1`. | Request shape |
| TC-025 | FR-KIOSK-023; UC-KIOSK-007 | integration | Given `LOCK` in force and `RELOAD_LOCK_SCHEDULES` `cmd-5`; server answers `200` with `S(mon, 10:00, 11:00)` at Mon 10:30. Then new set stored, order ended, kiosk visible by new schedule, ack `ok` for `cmd-5`. | Order ends |
| TC-026 | FR-KIOSK-023; UC-KIOSK-007 | integration | Given `LOCK` in force and `RELOAD_LOCK_SCHEDULES` `cmd-6`; server answers `500`, and separately the connection fails. Then stored set and order unchanged, kiosk unchanged, ack `error` for `cmd-6`. | Failure keeps state |
| TC-027 | FR-KIOSK-024; UC-KIOSK-006 | integration | Given `UNLOCK` in force. When start-up fetch returns a set different from stored. Then order ended. When it returns an identical set. Then order stays. | Different vs equal |
| TC-028 | FR-KIOSK-025; UC-KIOSK-006 | integration | Given schedules stored, process recreated with the server offline. Then schedules still apply. Given the file is corrupted (garbage bytes). Then it counts as no stored schedules (NORMAL, no crash); a later `200` rewrites it. | Unreadable file |
| TC-029 | FR-KIOSK-025 | unit | Given a `200` with an empty set. Then stored set is empty and the kiosk is NORMAL; a non-200 never overwrites the stored set. | Empty set is valid |
| TC-030 | FR-KIOSK-026; UC-KIOSK-008 | unit | Given the manifest test of FR-FGSERVICE-009. When the manifest contains the previous list plus `SCHEDULE_EXACT_ALARM` and `SYSTEM_ALERT_WINDOW`. Then it passes. When any other extra permission is added (e.g. `CAMERA`), or one of the two is missing. Then it fails. FR-FGSERVICE-008 assertions unchanged. | Exactly two additions |
| TC-031 | FR-KIOSK-001, 004, 005, 006; UC-KIOSK-001 | unit | Given the manifest and activity class. Then `ClockLockActivity` is declared `singleInstance`, `excludeFromRecents`, not exported; its back handler consumes Back (a simulated Back leaves the surface visible); the window requests immersive full screen (system bars hidden, transient on edge swipe). | Back gesture and button; one instance |
| TC-032 | FR-KIOSK-002; UC-KIOSK-001 | unit | Given clock Tue 2026-12-23 07:05, battery 85 % not charging. Then the view model texts are `07:05`, `martes, 23 de diciembre`, `85 %`. Given charging. Then `85 % cargando`. | 24 h format; zero padding; Spanish date |
| TC-033 | FR-KIOSK-002; UC-KIOSK-001 | unit | Given the kiosk layout. Then it contains only three text views and no button, input or clickable element. | No controls |
| TC-034 | FR-KIOSK-003; UC-KIOSK-001 | unit | Given kiosk visible at 07:05 and battery 85 %. When clock advances to 07:06 and battery to 84 %, then one minute tick. Then texts become `07:06` and `84 %` within the tick; at a date change 23:59 to 00:00 the date also updates. | Minute refresh; midnight |
| TC-035 | FR-KIOSK-007, 012; UC-KIOSK-001 | integration | Given visible kiosk. When state goes NORMAL. Then the surface is hidden (finish called once). Given the user left the kiosk (surface reports not in front) while state is LOCKED, and a re-application happens. Then the kiosk is shown again. When NORMAL and not visible. Then hiding is a no-op. | Reapply after Home |
| TC-036 | FR-KIOSK-012, 022 | integration | Given every decision point in turn: schedule change, command, time change, zone change, new schedules, start. Then each calls apply exactly once with the decided state. | All triggers |
| TC-037 | FR-KIOSK-027; UC-KIOSK-009 | unit | Given the layout/manifest. Then the activity does not set `FLAG_KEEP_SCREEN_ON`, does not block volume or power keys, does not use lock-task mode, and the only key intercepted is Back. | Emergency/SOS/volume/power not blocked |
| TC-038 | FR-KIOSK-027; UC-KIOSK-009 | unit | Given state LOCKED and the activity is sent behind another screen (alarm, incoming call), then it comes back to front (surface re-show) when the state is re-applied after the alarm/call ends. | Return after alarm or call |
| TC-039 | FR-KIOSK-028; UC-KIOSK-009 | unit | Given the activity code. Then it sets no `FLAG_TURN_SCREEN_ON`, `setTurnScreenOn`, `showWhenLocked` nor dismisses the keyguard; the fake surface records no wake request when entering with the screen off. | No screen change |
| TC-040 | FR-KIOSK-029; UC-KIOSK-009 | integration | Given kiosk visible and the service running. When a continuous tracking fix, a one-shot fix, an offline-queue flush and a command arrive (fake location, local server). Then the server receives the same requests as with the kiosk hidden (same test run twice, compared with literal expected counts). | Visible vs hidden |
| TC-041 | FR-KIOSK-030; UC-KIOSK-008, 010 | unit | Given `apps/locator/README.md`. When a doc test reads it. Then it contains the words kiosk, `LOCK`, `UNLOCK`, `RELOAD_LOCK_SCHEDULES`, the two `pm grant`/`appops` root commands naming `SCHEDULE_EXACT_ALARM` and `SYSTEM_ALERT_WINDOW`, and every manual checklist item: no-network schedule entry/exit, panel lock/unlock, Back, Recents, emergency call, alarm and audio, reboot inside a slot. | Each checklist item present |
| TC-042 | FR-KIOSK-017, 018, 022; UC-KIOSK-004, 006 | integration | Given an end-to-end flow "Night without network": schedule stored `S(mon-fri, 22:00, 07:00)`, airplane mode (no server). Clock Mon 22:00: kiosk visible with `22:00`; Back does nothing; Tue 07:00 hidden. Then "Reboot": recreated at 23:30 inside a slot with no network: kiosk visible. | Flow from spec |
| TC-043 | all | unit | Given the test sources. Then no file contains real hostnames, fingerprints or coordinates (ids are `device-test-1`, `cmd-N`). | No real data |
| TC-044 | FR-KIOSK-005; UC-KIOSK-001 | unit | Given kiosk visible and `LOCK` followed by a schedule re-application twice. Then the show count on the surface fake never exceeds one visible instance and a Back never reveals a second. | Single kiosk |

## Coverage

| FR | Cases |
|---|---|
| FR-KIOSK-001 | TC-031 |
| FR-KIOSK-002 | TC-032, TC-033 |
| FR-KIOSK-003 | TC-034 |
| FR-KIOSK-004 | TC-031, TC-042 |
| FR-KIOSK-005 | TC-014, TC-031, TC-044 |
| FR-KIOSK-006 | TC-031 |
| FR-KIOSK-007 | TC-035 |
| FR-KIOSK-008 | TC-001 |
| FR-KIOSK-009 | TC-004 |
| FR-KIOSK-010 | TC-004 |
| FR-KIOSK-011 | TC-002 |
| FR-KIOSK-012 | TC-016, TC-035, TC-036 |
| FR-KIOSK-013 | TC-005 |
| FR-KIOSK-014 | TC-001, TC-006, TC-007, TC-008 |
| FR-KIOSK-015 | TC-003 |
| FR-KIOSK-016 | TC-009, TC-010, TC-011 |
| FR-KIOSK-017 | TC-012, TC-013, TC-014, TC-042 |
| FR-KIOSK-018 | TC-012, TC-015, TC-016 |
| FR-KIOSK-019 | TC-008, TC-017 |
| FR-KIOSK-020 | TC-018, TC-019 |
| FR-KIOSK-021 | TC-020, TC-021 |
| FR-KIOSK-022 | TC-022, TC-023, TC-024, TC-036 |
| FR-KIOSK-023 | TC-025, TC-026 |
| FR-KIOSK-024 | TC-027 |
| FR-KIOSK-025 | TC-023, TC-028, TC-029 |
| FR-KIOSK-026 | TC-007, TC-030 |
| FR-KIOSK-027 | TC-037, TC-038 |
| FR-KIOSK-028 | TC-039 |
| FR-KIOSK-029 | TC-040 |
| FR-KIOSK-030 | TC-041 |

Acceptance criteria map: 1 to TC-001; 2 to TC-002, TC-003; 3 to TC-009 to TC-011; 4 to TC-017, TC-012; 5 to TC-012,
TC-015, TC-016, TC-018; 6 to TC-022 to TC-027; 7 to TC-020, TC-021; 8 to TC-030; 9 to TC-043.

Not provable on the JVM, left to the manual checklist (FR-KIOSK-030): the real immersive look, Recents list, emergency
call, alarm sounding and audio playing under the kiosk, screen-off behaviour on a real device, Doze timing.
