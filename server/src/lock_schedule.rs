//! Lock schedules: days, hours and the time zone they are read in (#127).

/// The time zone in which lock schedules are read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Zone {
    name: String,
}

impl Zone {
    /// `Europe/Madrid`, the zone when `ATALAYA_TIMEZONE` is unset.
    pub fn default_madrid() -> Self {
        Self {
            name: "Europe/Madrid".to_string(),
        }
    }

    /// The IANA name of the zone.
    pub fn name(&self) -> &str {
        &self.name
    }
}
