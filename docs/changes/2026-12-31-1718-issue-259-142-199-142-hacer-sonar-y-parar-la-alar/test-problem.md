# Locked test problem

Test: `server/tests/anti_theft_alarm_close.rs`, `tc_028_the_alarm_commands_add_no_reload_anti_theft` (lines 352-365).

## What it asserts

```rust
let reloads_before = rows_of(&env, DEV_A, RELOAD).await.len();          // 0
common::anti_theft::activated(&env, DEV_A).await;
let reloads_on_activation = rows_of(&env, DEV_A, RELOAD).await.len() - reloads_before; // 1
ringing(&env, DEV_A, T0 + HOUR - 120_000, T0 + HOUR - 60_000).await;  // GET /commands delivers the ACTIVATED reload: it becomes `sent`
at(&env, T0 + HOUR);
expire(&env).await;                                                     // the activation expires: EXPIRED event
let reloads = rows_of(&env, DEV_A, RELOAD).await.len() - reloads_before; // 2
assert_eq!(reloads, reloads_on_activation);                             // 2 != 1
```

## Why it is wrong

The expiry of the activation registers an `EXPIRED` event, and every registered event records its alert with a
`RELOAD_ANTI_THEFT` unless one is already `pending` (#151, already on `main`):

- `server/README.md`, «Command RELOAD_ANTI_THEFT»: "Created in the same transaction as every registered event (activate
  from the panel or the device, renew, deactivate, expiry, also at start-up) … unless the device already has one in
  `pending`; a `sent`, `ok` or `error` one does not count."
- `server/src/anti_theft.rs` module doc and `anti_theft_alerts::record_alert`.
- FR-ALARM-021 only says the expiry creates no `ANTI_THEFT_CHANGED`; FR-ALARM-033 says *sound and stop* create no
  `RELOAD_ANTI_THEFT`. Nothing in this change removes the expiry's own `RELOAD_ANTI_THEFT`.

In the test, `ringing` delivers every pending command of `dev-a` (the activation's `RELOAD_ANTI_THEFT` becomes `sent`),
so the expiry legitimately creates a second one. The count compares "reloads after activation + expiry" with
"reloads after activation alone", so it fails for any implementation that keeps the #151 behaviour whenever the
activation's reload was delivered before the expiry (which `ringing` always does, through `GET /commands`). The alarm
commands themselves create no `RELOAD_ANTI_THEFT` (verified: the only extra one is
the `EXPIRED` event's).

## Suggested fix

Measure what the alarm adds, not what the expiry adds. For example, compare with a twin run without the alarm, or
count the reloads before and after the `ringing` step and after the expiry against a baseline of activation + expiry:

```rust
let baseline = /* same steps without `ringing` */ 2;
assert_eq!(reloads, baseline);
```

or assert that no `RELOAD_ANTI_THEFT` is created between `sounded`/`stopped` and their answers.

## Also needed from the tests stage (existing test, outside `tests.lock`)

`server/tests/contact_sync.rs`, `tc_015_the_schema_has_only_the_known_tables` (line 638) lists every table of the
schema. The migration this change's technical specification requires (`20261231090000_anti_theft_alarms.sql`) adds
`anti_theft_alarms` and `anti_theft_alarm_pin_failures`, so the expected set must gain those two names. Test files
are restored after the developer stage, so the developer cannot make this edit.

## State of the implementation

Every other test of this change passes (`anti_theft_alarm_{sound,delivery,stop,close,reports,commands,queries,
listeners,readme}`: 167 of 168).
