# Locked test problems

## 1. README number checks contradict each other

These tests cannot all pass on the same `server/README.md`:

- `server/tests/anti_theft_alert_readme.rs`,
  `tc_073_the_readme_documents_the_alert_routes_objects_conversion_command_and_codes` (this change, TS-ANTIALERT-014),
  requires the README to contain `+34600000000` and `+33600000000`. These are the only example numbers TS-014 allows.
- `server/tests/contact_sync_readme.rs`, `tc_016_readme_phone_numbers_are_fake_examples`, and
  `server/tests/call_policy_panel_readme.rs`, `tc_064_readme_phone_numbers_are_fake_examples`, reject any `+` followed
  by 6 or more digits that do not start with `1555555`.

With the README written to TS-014, both older tests fail:
`left: ["34600000000", "33600000000", …] right: []`. Without those numbers, TC-073 fails.

Fix for the tests: the two older checks should also accept the example numbers of FR-ANTIALERT-010. For example, use
the `is_example` rule of `anti_theft_alert_readme.rs` (at most one digit other than `0` and `1` after the country
code), or allow-list `34600000000` and `33600000000` next to `1555555`.

## 2. Map page text may no longer contain «antirrobo»

`server/tests/tracking_status_anti_theft_browser.rs`, `tc_021_a_later_moving_sample_replaces_the_antirrobo_line`,
asserts `view.page_text.contains("antirrobo") == false` on the map page. FR-ANTIALERT-058 and TS-ANTIALERT-012 require
the map page to show a «Modo antirrobo» link (`#anti-theft-link`, also checked by
`anti_theft_alert_browser.rs` TC-035). Result: `left: ("Rastreo: en movimiento", true) right: (…, false)`.

Fix for the test: check that the tracking/status block has no «antirrobo» line, not the whole page text. Another
option is to exclude the text of `#anti-theft-link`.

## 3. Start-up expiry test races the server

Test: `server/tests/anti_theft_alert_events.rs`,
`tc_016_the_expiry_recorded_at_start_has_recipients_and_a_reload` (TC-016).

### Problem

The test races against the server's start-up expiry pass, so no implementation can make it pass reliably.

`RunningServer::start_with` (`server/tests/common/mod.rs`) awaits `Server::bind`, then *spawns* `Server::run` and
returns immediately. The start-up expiry (`anti_theft::tick`) runs inside `run`, after the start-up purge and the lock
tick and before the listeners accept. The test then reads the alerts and the commands at once, through `env` (an
in-process router on its own pool), not through the started server. Nothing waits for the start-up work to finish.

Observed results with the implementation in place:

- With the start-up order as it is (purge, lock tick, anti-theft tick): `left: (None, 1)`. The alerts were read before
  the `EXPIRED` was committed, and the reload count was read after it.
- With the anti-theft tick moved first (tried, then reverted): `left: (None, 0)`. Both reads came before the commit.

So whether it passes depends on how the spawned task and the test's queries interleave.

The existing start-up tests of the same kind wait for the listener before they read. For example
`anti_theft_notice_expiry.rs` calls `get_over_tcp(server.panel, "/healthz", …)` first. Because `run` only accepts after
the start-up expiry, that wait guarantees the expiry is committed.

### Fix for the test

After `RunningServer::start_with(…)`, wait for the server to accept before reading, as the other start-up tests do:

```rust
let (server, _) = RunningServer::start_with(&path, &[], Clock::manual(T0 + 5 * HOUR)).await;
let (served, _) = common::get_over_tcp(server.panel, "/healthz", &[]).await;
assert!(served.contains(" 200 "), "the server serves: {served}");
let events = alert_events(&env, DEV_A).await;
```

The implementation records the start-up `EXPIRED` with its recipients and creates and delivers its
`RELOAD_ANTI_THEFT` (`anti_theft::tick` → `expire_rows` → `insert_event` → `anti_theft_alerts::record_alert`). The
periodic-pass variants of TC-016 in the same file, which call `tick` directly, pass.
