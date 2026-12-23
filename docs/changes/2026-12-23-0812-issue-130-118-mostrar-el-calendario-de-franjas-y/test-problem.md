# Locked test problem: `server/tests/lock_panel.rs::tc_020_the_feature_path_on_the_server`

## What the test does

Lines 373-376 `PUT` a schedule straight to the server with its days out of order
(`["fri","mon","wed","tue","thu"]`). The test then expects both the `PUT` answer and the next `GET` to return the
days in week order (`["mon","tue","wed","thu","fri"]`, `DISABLED_NIGHT`).

## Why it is wrong

- **FR-LOCK-004** (`docs/specifications/lock-schedules/functional.md:121`) says the server returns "en cada franja,
  el orden de `days` enviados", so it keeps the order it was sent.
- The existing test `server/tests/lock_schedules_panel.rs:35-39` checks exactly that: it sends `["fri","mon"]` and
  expects `["fri","mon"]` back. That test is not part of this change.
- The specifications of #130 do not change how the server stores days. TS-LOCKPANEL-010 puts the week ordering in the
  page (`lock.js` sends days "in week order"), and the files to change in `technical.md` do not include
  `lock_schedule.rs`.

So TC-020 and `lock_schedules_panel.rs` cannot both pass. Making the server sort the days would break FR-LOCK-004 and
its test.

## Fix

In `tc_020_the_feature_path_on_the_server`, send the days in week order: use `DISABLED_NIGHT` instead of `shuffled`
on line 375. That matches what the page sends (TS-LOCKPANEL-010). TC-028 in the browser already checks the page's
week ordering end to end. The alternative is to change FR-LOCK-004 and `lock_schedules_panel.rs` through the owner,
which is outside this change.

## State of the implementation

Everything else in this change is implemented: the migration, `acked_at`, `last_command`, the `/lock/{device}` page,
the links and the README. Every other test passes: all of `lock_panel.rs` except TC-020, plus `lock_panel_page.rs`,
`lock_panel_readme.rs`, the 43 tests of `lock_panel_browser.rs`, and the rest of the suite. In one full run,
`map_browser.rs::tc_018_a_device_with_no_fixes_today_shows_the_empty_day_message` failed once while the machine was
loaded; it passed when run on its own.
