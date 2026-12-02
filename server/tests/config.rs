use std::path::PathBuf;
use std::time::Duration;

use atalaya_server::{Config, ConfigError};

fn lookup<'a>(vars: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
    move |name| {
        vars.iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value.to_string())
    }
}

#[test]
fn defaults_apply_when_nothing_is_set() {
    let config = Config::from_lookup(lookup(&[])).unwrap();

    assert_eq!(config.device_port, 8080);
    assert_eq!(config.panel_port, 8081);
    assert_eq!(config.database_path, PathBuf::from("atalaya.db"));
    assert_eq!(config.fingerprint_header, "x-client-cert-sha256");
}

#[test]
fn every_setting_can_be_overridden() {
    let config = Config::from_lookup(lookup(&[
        ("ATALAYA_DEVICE_PORT", "9000"),
        ("ATALAYA_PANEL_PORT", "9001"),
        ("ATALAYA_DATABASE_PATH", "/var/lib/atalaya/data.db"),
        ("ATALAYA_FINGERPRINT_HEADER", "Cf-Cert-Fingerprint-Sha256"),
    ]))
    .unwrap();

    assert_eq!(config.device_port, 9000);
    assert_eq!(config.panel_port, 9001);
    assert_eq!(
        config.database_path,
        PathBuf::from("/var/lib/atalaya/data.db")
    );
    assert_eq!(config.fingerprint_header, "cf-cert-fingerprint-sha256");
}

#[test]
fn a_port_that_is_not_a_number_is_rejected() {
    let error = Config::from_lookup(lookup(&[("ATALAYA_PANEL_PORT", "http")])).unwrap_err();

    assert_eq!(
        error,
        ConfigError::InvalidPort {
            variable: "ATALAYA_PANEL_PORT",
            value: "http".into()
        }
    );
}

#[test]
fn an_invalid_header_name_is_rejected() {
    let error =
        Config::from_lookup(lookup(&[("ATALAYA_FINGERPRINT_HEADER", "bad header")])).unwrap_err();

    assert_eq!(
        error,
        ConfigError::InvalidHeaderName {
            value: "bad header".into()
        }
    );
}

#[test]
fn the_device_api_and_the_panel_cannot_share_a_port() {
    let error = Config::from_lookup(lookup(&[
        ("ATALAYA_DEVICE_PORT", "9000"),
        ("ATALAYA_PANEL_PORT", "9000"),
    ]))
    .unwrap_err();

    assert_eq!(error, ConfigError::SharedPort { port: 9000 });
}

/// TC-010
#[test]
fn tc_010_retention_defaults_to_168_hours() {
    let config = Config::from_lookup(lookup(&[])).unwrap();

    assert_eq!(config.retention, Duration::from_secs(604_800));
}

/// TC-011
#[test]
fn tc_011_valid_retention_values_are_taken_in_hours() {
    let read = |value: &str| {
        Config::from_lookup(lookup(&[("ATALAYA_RETENTION_HOURS", value)]))
            .map(|config| config.retention)
    };

    assert_eq!(
        [read("1"), read("2"), read("24"), read("87600")],
        [
            Ok(Duration::from_secs(3_600)),
            Ok(Duration::from_secs(7_200)),
            Ok(Duration::from_secs(86_400)),
            Ok(Duration::from_secs(315_360_000)),
        ]
    );
}

/// TC-013
#[test]
fn tc_013_invalid_retention_values_are_rejected_naming_the_value() {
    let values = [
        ("0", r#""0""#),
        ("-1", r#""-1""#),
        ("+5", r#""+5""#),
        ("1.5", r#""1.5""#),
        ("abc", r#""abc""#),
        (" 5", r#"" 5""#),
        ("5 ", r#""5 ""#),
        ("87601", r#""87601""#),
        ("", r#""""#),
        ("99999999999999999999", r#""99999999999999999999""#),
    ];
    let wrong: Vec<(&str, String)> = values
        .iter()
        .filter_map(|(value, quoted)| {
            match Config::from_lookup(lookup(&[("ATALAYA_RETENTION_HOURS", value)])) {
                Err(error)
                    if error.to_string().contains("ATALAYA_RETENTION_HOURS")
                        && error.to_string().contains(quoted) =>
                {
                    None
                }
                other => Some((*value, format!("{other:?}"))),
            }
        })
        .collect();

    assert_eq!(wrong, Vec::<(&str, String)>::new());
}
