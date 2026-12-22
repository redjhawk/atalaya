//! Lock schedules: days, hours and the time zone they are read in (#127).
//!
//! Pure logic: no I/O and no clock. Instants are Unix milliseconds.

use std::fmt;

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::{AmbiguousOffset, TimeZone};
use serde::{Serialize, Serializer};
use serde_json::Value;

/// Most schedules one device may have.
const MAX_SCHEDULES: usize = 50;

/// The time zone in which lock schedules are read. Two zones are equal when
/// they have the same IANA name.
#[derive(Debug, Clone)]
pub struct Zone {
    name: String,
    tz: TimeZone,
}

impl PartialEq for Zone {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

impl Eq for Zone {}

impl Zone {
    /// `Europe/Madrid`, the zone when `ATALAYA_TIMEZONE` is unset.
    pub fn default_madrid() -> Self {
        Self::parse("Europe/Madrid").expect("the bundled time zone database has Europe/Madrid")
    }

    /// The zone of an IANA name; `None` when the name is empty or unknown.
    pub fn parse(name: &str) -> Option<Self> {
        if name.is_empty() {
            return None;
        }
        let tz = TimeZone::get(name).ok()?;
        Some(Self {
            name: name.to_string(),
            tz,
        })
    }

    /// The IANA name of the zone.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The local date of an instant.
    fn date_of(&self, at_ms: i64) -> Option<Date> {
        let instant = Timestamp::from_millisecond(at_ms).ok()?;
        Some(self.tz.to_datetime(instant).date())
    }

    /// The instant of a local time: in a gap, the instant the clock jumps
    /// (02:30 on the spring change in Madrid is 03:00 local); in an overlap,
    /// the first occurrence.
    fn instant(&self, date: Date, time: Hm) -> Option<i64> {
        let local = date.at(time.hour(), time.minute(), 0, 0);
        let ambiguous = self.tz.to_ambiguous_timestamp(local);
        let instant = match ambiguous.offset() {
            // Read with the later offset, the local time falls before the
            // jump, so the next transition is the jump itself.
            AmbiguousOffset::Gap { after, .. } => {
                let before_jump = after.to_timestamp(local).ok()?;
                self.tz.following(before_jump).next()?.timestamp()
            }
            _ => ambiguous.compatible().ok()?,
        };
        Some(instant.as_millisecond())
    }
}

/// A day of the week on which a schedule starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Day {
    Mon,
    Tue,
    Wed,
    Thu,
    Fri,
    Sat,
    Sun,
}

impl Day {
    const ALL: [Self; 7] = [
        Self::Mon,
        Self::Tue,
        Self::Wed,
        Self::Thu,
        Self::Fri,
        Self::Sat,
        Self::Sun,
    ];

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Mon => "mon",
            Self::Tue => "tue",
            Self::Wed => "wed",
            Self::Thu => "thu",
            Self::Fri => "fri",
            Self::Sat => "sat",
            Self::Sun => "sun",
        }
    }

    pub(crate) fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|day| day.as_str() == text)
    }

    fn of(date: Date) -> Self {
        let offset = date.weekday().to_monday_zero_offset();
        Self::ALL[usize::try_from(offset).unwrap_or_default() % 7]
    }
}

/// A local time `HH:MM`, as minutes since midnight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Hm(u16);

impl Hm {
    /// Exactly `HH:MM`, from `00:00` to `23:59`.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let bytes = text.as_bytes();
        let digit = |i: usize| {
            bytes
                .get(i)
                .filter(|b| b.is_ascii_digit())
                .map(|b| u16::from(b - b'0'))
        };
        if bytes.len() != 5 || bytes[2] != b':' {
            return None;
        }
        let hour = digit(0)? * 10 + digit(1)?;
        let minute = digit(3)? * 10 + digit(4)?;
        (hour < 24 && minute < 60).then_some(Self(hour * 60 + minute))
    }

    fn hour(self) -> i8 {
        i8::try_from(self.0 / 60).unwrap_or_default()
    }

    fn minute(self) -> i8 {
        i8::try_from(self.0 % 60).unwrap_or_default()
    }
}

impl fmt::Display for Hm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}", self.0 / 60, self.0 % 60)
    }
}

impl Serialize for Hm {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

/// One lock schedule, serialised with exactly these fields in this order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Schedule {
    pub days: Vec<Day>,
    pub start: Hm,
    pub end: Hm,
    pub enabled: bool,
}

/// Why a schedule set was rejected: the first problem found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InvalidSchedules(String);

impl fmt::Display for InvalidSchedules {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid schedules: {}", self.0)
    }
}

fn invalid(problem: impl Into<String>) -> InvalidSchedules {
    InvalidSchedules(problem.into())
}

/// Reads a `{"schedules": [...]}` body. Unknown fields are ignored.
pub(crate) fn parse_set(body: &[u8]) -> Result<Vec<Schedule>, InvalidSchedules> {
    let value: Value = serde_json::from_slice(body).map_err(|_| invalid("body is not JSON"))?;
    let Some(list) = value.get("schedules").and_then(Value::as_array) else {
        return Err(invalid("schedules must be a list"));
    };
    if list.len() > MAX_SCHEDULES {
        return Err(invalid(format!("at most {MAX_SCHEDULES} schedules")));
    }
    list.iter()
        .enumerate()
        .map(|(i, item)| parse_schedule(i, item))
        .collect()
}

fn parse_schedule(i: usize, item: &Value) -> Result<Schedule, InvalidSchedules> {
    let field = |name: &str| format!("schedules[{i}].{name}");
    if !item.is_object() {
        return Err(invalid(format!("schedules[{i}] must be an object")));
    }
    let days = parse_days(&item["days"]).ok_or_else(|| {
        invalid(format!(
            "{} must be a non-empty list of distinct days from mon to sun",
            field("days")
        ))
    })?;
    let hour = |name: &str| {
        item[name].as_str().and_then(Hm::parse).ok_or_else(|| {
            invalid(format!(
                "{} must be a time HH:MM from 00:00 to 23:59",
                field(name)
            ))
        })
    };
    let start = hour("start")?;
    let end = hour("end")?;
    if start == end {
        return Err(invalid(format!("{} must differ from end", field("start"))));
    }
    let enabled = item["enabled"]
        .as_bool()
        .ok_or_else(|| invalid(format!("{} must be true or false", field("enabled"))))?;
    Ok(Schedule {
        days,
        start,
        end,
        enabled,
    })
}

fn parse_days(value: &Value) -> Option<Vec<Day>> {
    let list = value.as_array().filter(|list| !list.is_empty())?;
    let mut days = Vec::with_capacity(list.len());
    for item in list {
        let day = item.as_str().and_then(Day::parse)?;
        if days.contains(&day) {
            return None;
        }
        days.push(day);
    }
    Some(days)
}

/// The `(start, end)` instants of every enabled schedule starting on a local
/// date from `first` to `last`, both included.
fn slots(schedules: &[Schedule], zone: &Zone, first: Date, last: Date) -> Vec<(i64, i64)> {
    let mut found = Vec::new();
    let mut date = first;
    while date <= last {
        let day = Day::of(date);
        for schedule in schedules
            .iter()
            .filter(|s| s.enabled && s.days.contains(&day))
        {
            let end_date = if schedule.start > schedule.end {
                date.tomorrow().ok()
            } else {
                Some(date)
            };
            let start = zone.instant(date, schedule.start);
            let end = end_date.and_then(|d| zone.instant(d, schedule.end));
            if let (Some(start), Some(end)) = (start, end) {
                found.push((start, end));
            }
        }
        let Ok(next) = date.tomorrow() else { break };
        date = next;
    }
    found
}

/// Whether an enabled schedule covers the instant (`start <= at < end`).
pub(crate) fn covered(schedules: &[Schedule], zone: &Zone, at_ms: i64) -> bool {
    let Some(today) = zone.date_of(at_ms) else {
        return false;
    };
    let first = today.yesterday().unwrap_or(today);
    slots(schedules, zone, first, today)
        .into_iter()
        .any(|(start, end)| start <= at_ms && at_ms < end)
}

/// Whether a slot change (a start or an end of an enabled schedule) lies in
/// `(after, up_to]`. The pattern repeats weekly, so one week past `after` is
/// enough, however far `up_to` is.
pub(crate) fn changed_between(
    schedules: &[Schedule],
    zone: &Zone,
    after_ms: i64,
    up_to_ms: i64,
) -> bool {
    if up_to_ms <= after_ms {
        return false;
    }
    let (Some(from), Some(to)) = (zone.date_of(after_ms), zone.date_of(up_to_ms)) else {
        return false;
    };
    let first = from.yesterday().unwrap_or(from);
    let week_after = from.checked_add(jiff::Span::new().days(8)).unwrap_or(from);
    let last = to.tomorrow().unwrap_or(to).min(week_after);
    slots(schedules, zone, first, last)
        .into_iter()
        .flat_map(|(start, end)| [start, end])
        .any(|change| after_ms < change && change <= up_to_ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zone_names_that_are_not_iana_are_rejected() {
        for name in ["", "Madrid", "Europe/Nowhere", "+01:00"] {
            assert!(Zone::parse(name).is_none(), "{name:?}");
        }
        for name in ["Europe/Madrid", "UTC", "America/New_York"] {
            assert!(Zone::parse(name).is_some(), "{name:?}");
        }
    }

    #[test]
    fn hours_are_exactly_hh_mm() {
        assert_eq!(
            Hm::parse("23:59").map(|hm| hm.to_string()),
            Some("23:59".into())
        );
        for text in ["7:00", "24:00", "22:60", "22:00:00", "aa:bb", ""] {
            assert!(Hm::parse(text).is_none(), "{text:?}");
        }
    }
}
