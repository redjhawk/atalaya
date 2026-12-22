//! The zone of the lock schedules (#127): `ATALAYA_TIMEZONE`, its default and
//! the daylight-saving changes. TC-062..TC-065.

mod common;

use common::lock::*;
use common::{Cli, FP_A, NAME, free_port};
use tempfile::TempDir;

/// Ticks at `instant` and returns the `LOCK`/`UNLOCK` the device receives,
/// acking them.
async fn tick_and_drain(env: &LockEnv, instant: &str) -> Vec<(String, Option<String>)> {
    env.tick_at(at_utc(instant)).await;
    env.drain(DEV_A, common::FP_A)
        .await
        .iter()
        .filter(|c| c["type"] == "LOCK" || c["type"] == "UNLOCK")
        .map(|c| {
            (
                c["type"].as_str().unwrap_or_default().to_string(),
                c["reason"].as_str().map(str::to_string),
            )
        })
        .collect()
}

/// `schedules` stored for `dev-a` at `now` in `env`, commands acked.
async fn store(env: &LockEnv, schedules: &[&str]) {
    env.put_ok(DEV_A, &set_of(schedules)).await;
    env.drain(DEV_A, FP_A).await;
}

fn lock() -> Vec<(String, Option<String>)> {
    vec![kind("LOCK", Some("schedule"))]
}

fn unlock() -> Vec<(String, Option<String>)> {
    vec![kind("UNLOCK", Some("schedule"))]
}

/// TC-062
#[tokio::test]
async fn tc_062_without_atalaya_timezone_schedules_are_read_in_madrid_in_winter() {
    let env = LockEnv::new(mon_noon_winter()).await;
    store(&env, &[MON_NIGHT]).await;

    let seen = vec![
        tick_and_drain(&env, "2026-01-05T20:59:59Z").await,
        tick_and_drain(&env, "2026-01-05T21:00:30Z").await,
    ];

    assert_eq!(seen, vec![vec![], lock()]);
}

/// TC-062
#[tokio::test]
async fn tc_062_without_atalaya_timezone_schedules_are_read_in_madrid_in_summer() {
    let env = LockEnv::new(at_utc("2026-07-06T10:00:00Z")).await;
    store(&env, &[MON_NIGHT]).await;

    let seen = vec![
        tick_and_drain(&env, "2026-07-06T19:59:59Z").await,
        tick_and_drain(&env, "2026-07-06T20:00:30Z").await,
    ];

    assert_eq!(seen, vec![vec![], lock()]);
}

/// TC-063
#[tokio::test]
async fn tc_063_atalaya_timezone_utc_reads_the_schedules_in_utc() {
    let env = LockEnv::with_timezone(mon_noon_winter(), "UTC").await;
    store(&env, &[MON_NIGHT]).await;

    let seen = vec![
        tick_and_drain(&env, "2026-01-05T21:59:59Z").await,
        tick_and_drain(&env, "2026-01-05T22:00:30Z").await,
    ];

    assert_eq!(seen, vec![vec![], lock()]);
}

/// TC-063
#[tokio::test]
async fn tc_063_atalaya_timezone_new_york_reads_the_schedules_in_new_york() {
    let env = LockEnv::with_timezone(at_utc("2026-01-05T17:00:00Z"), "America/New_York").await;
    store(&env, &[MON_NIGHT]).await;

    let seen = vec![
        tick_and_drain(&env, "2026-01-06T02:59:59Z").await,
        tick_and_drain(&env, "2026-01-06T03:00:30Z").await,
    ];

    assert_eq!(seen, vec![vec![], lock()]);
}

/// TC-064
#[test]
fn tc_064_serve_refuses_an_invalid_atalaya_timezone_before_listening() {
    let mut wrong = Vec::new();
    for value in ["Europe/Nowhere", "Madrid", "+01:00", ""] {
        let dir = TempDir::new().unwrap();
        let (device, panel) = (free_port(), free_port());
        let outcome = Cli::database(&dir.path().join("atalaya.db"))
            .env("ATALAYA_DEVICE_PORT", device.to_string())
            .env("ATALAYA_PANEL_PORT", panel.to_string())
            .env("ATALAYA_TIMEZONE", value)
            .run(&[]);
        let refused = [device, panel]
            .iter()
            .all(|port| std::net::TcpStream::connect(("127.0.0.1", *port)).is_err());
        let named = outcome.stderr.contains("ATALAYA_TIMEZONE")
            && outcome.stderr.contains(&format!("\"{value}\""));
        if !(outcome.failed() && named && refused) {
            wrong.push(format!("{value:?}: {outcome:?}, ports refused: {refused}"));
        }
    }

    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// TC-064
#[test]
fn tc_064_cli_commands_ignore_atalaya_timezone() {
    let mut wrong = Vec::new();
    for value in ["Europe/Nowhere", "Madrid", "+01:00", ""] {
        let dir = TempDir::new().unwrap();
        let outcome = Cli::database(&dir.path().join("atalaya.db"))
            .env("ATALAYA_TIMEZONE", value)
            .run(&["device", "add", DEV_A, NAME, FP_A]);
        if !outcome.succeeded() {
            wrong.push(format!("{value:?}: {outcome:?}"));
        }
    }

    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// TC-065
#[tokio::test]
async fn tc_065_a_start_in_the_spring_gap_locks_at_three_local() {
    let env = LockEnv::new(at_utc("2026-03-28T12:00:00Z")).await;
    store(&env, &[&daily("02:30", "05:00", true)]).await;

    let seen = vec![
        tick_and_drain(&env, "2026-03-29T00:59:59Z").await,
        tick_and_drain(&env, "2026-03-29T01:00:30Z").await,
    ];

    assert_eq!(seen, vec![vec![], lock()]);
}

/// TC-065
#[tokio::test]
async fn tc_065_an_end_in_the_autumn_overlap_is_the_first_occurrence() {
    let env = LockEnv::new(at_utc("2026-10-24T23:30:00Z")).await;
    env.put_ok(DEV_A, &set_of(&[&daily("01:00", "02:30", true)]))
        .await;
    let at_put = lock_unlock(&env.commands(DEV_A, FP_A).await);
    env.drain(DEV_A, FP_A).await;

    let seen = vec![
        at_put,
        tick_and_drain(&env, "2026-10-25T00:29:59Z").await,
        tick_and_drain(&env, "2026-10-25T00:30:30Z").await,
        tick_and_drain(&env, "2026-10-25T01:30:30Z").await,
    ];

    assert_eq!(seen, vec![lock(), vec![], unlock(), vec![]]);
}
