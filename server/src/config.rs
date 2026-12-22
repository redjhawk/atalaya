//! Runtime configuration, read from environment variables.

use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

use axum::http::HeaderName;

use crate::Zone;

pub const DEVICE_PORT: &str = "ATALAYA_DEVICE_PORT";
pub const PANEL_PORT: &str = "ATALAYA_PANEL_PORT";
pub const DATABASE_PATH: &str = "ATALAYA_DATABASE_PATH";
pub const FINGERPRINT_HEADER: &str = "ATALAYA_FINGERPRINT_HEADER";
pub const RETENTION_HOURS: &str = "ATALAYA_RETENTION_HOURS";
pub const TIMEZONE: &str = "ATALAYA_TIMEZONE";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// Port of the device API listener. `0` asks the OS for a free port.
    pub device_port: u16,
    /// Port of the panel listener. `0` asks the OS for a free port.
    pub panel_port: u16,
    /// SQLite database file. Created on startup when missing.
    pub database_path: PathBuf,
    /// Request header in which the edge forwards the client certificate
    /// fingerprint (ADR 0003).
    pub fingerprint_header: HeaderName,
    /// Age after which fixes and samples are purged.
    pub retention: Duration,
    /// Zone in which the lock schedules are read.
    pub timezone: Zone,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    InvalidPort {
        variable: &'static str,
        value: String,
    },
    InvalidHeaderName {
        value: String,
    },
    /// The device API and the panel must never share a listener: the
    /// fingerprint header is only trusted on the device one.
    SharedPort {
        port: u16,
    },
    InvalidRetention {
        value: String,
    },
    InvalidTimezone {
        value: String,
    },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPort { variable, value } => {
                write!(f, "{variable} must be a port number, got {value:?}")
            }
            Self::InvalidHeaderName { value } => {
                write!(
                    f,
                    "{FINGERPRINT_HEADER} must be a valid header name, got {value:?}"
                )
            }
            Self::SharedPort { port } => {
                write!(
                    f,
                    "{DEVICE_PORT} and {PANEL_PORT} must differ, both are {port}"
                )
            }
            Self::InvalidRetention { value } => {
                write!(
                    f,
                    "{RETENTION_HOURS} must be a whole number of hours from 1 to 87600, got {value:?}"
                )
            }
            Self::InvalidTimezone { value } => {
                write!(
                    f,
                    "{TIMEZONE} must be an IANA time zone name such as Europe/Madrid, got {value:?}"
                )
            }
        }
    }
}

impl std::error::Error for ConfigError {}

impl Config {
    /// Reads the configuration from the process environment.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|name| std::env::var(name).ok())
    }

    /// Reads the configuration from any variable source. Unset variables
    /// take their default.
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let device_port = port(&lookup, DEVICE_PORT, 8080)?;
        let panel_port = port(&lookup, PANEL_PORT, 8081)?;
        if device_port == panel_port && device_port != 0 {
            return Err(ConfigError::SharedPort { port: device_port });
        }

        let database_path = lookup(DATABASE_PATH)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("atalaya.db"));

        let header = lookup(FINGERPRINT_HEADER).unwrap_or_else(|| "x-client-cert-sha256".into());
        let fingerprint_header = HeaderName::try_from(header.as_str())
            .map_err(|_| ConfigError::InvalidHeaderName { value: header })?;

        let retention = retention(&lookup)?;

        let timezone = match lookup(TIMEZONE) {
            None => Zone::default_madrid(),
            Some(value) => Zone::parse(&value).ok_or(ConfigError::InvalidTimezone { value })?,
        };

        Ok(Self {
            device_port,
            panel_port,
            database_path,
            fingerprint_header,
            retention,
            timezone,
        })
    }
}

/// Longest accepted retention: ten years of hours.
const MAX_RETENTION_HOURS: u32 = 87_600;

fn retention(lookup: &impl Fn(&str) -> Option<String>) -> Result<Duration, ConfigError> {
    let Some(value) = lookup(RETENTION_HOURS) else {
        return Ok(Duration::from_secs(168 * 3600));
    };
    // `str::parse` alone would accept a leading `+`.
    let hours = Some(&value)
        .filter(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|v| v.parse::<u32>().ok())
        .filter(|hours| (1..=MAX_RETENTION_HOURS).contains(hours));
    match hours {
        Some(hours) => Ok(Duration::from_secs(u64::from(hours) * 3600)),
        None => Err(ConfigError::InvalidRetention { value }),
    }
}

fn port(
    lookup: &impl Fn(&str) -> Option<String>,
    variable: &'static str,
    default: u16,
) -> Result<u16, ConfigError> {
    match lookup(variable) {
        None => Ok(default),
        Some(value) => value
            .parse()
            .map_err(|_| ConfigError::InvalidPort { variable, value }),
    }
}
