//! The body of `POST /telemetry/{device}`: a batch of fixes and samples, each
//! with the id the device gave it. `parse` checks the rules in a fixed order
//! and names the first problem, so the same body always gets the same
//! message. Fields outside the rules are never read.

use std::collections::HashSet;
use std::fmt;

use serde_json::{Map, Value};

/// Most fixes, and most samples, in one batch.
pub const MAX_ITEMS: usize = 500;

#[derive(Debug, Clone, PartialEq)]
pub struct Batch {
    pub fixes: Vec<Fix>,
    pub samples: Vec<Sample>,
}

/// One location reading.
#[derive(Debug, Clone, PartialEq)]
pub struct Fix {
    pub id: String,
    pub lat: f64,
    pub lon: f64,
    /// Accuracy in metres.
    pub acc: f64,
    /// Unix milliseconds, device clock.
    pub ts: i64,
    pub prov: Provider,
}

/// One battery and network reading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sample {
    pub id: String,
    /// Unix milliseconds, device clock.
    pub ts: i64,
    /// Percentage, 0 to 100.
    pub battery_level: i64,
    pub charging: bool,
    pub network_type: NetworkType,
    /// dBm; always `None` with `NetworkType::None`.
    pub signal: Option<i64>,
    /// The tracking state the device reported; `None` from older locators.
    pub tracking: Option<Tracking>,
}

/// The tracking state of a sample; `since` exists only with `Still`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tracking {
    Moving,
    Still { since: i64 },
    Reduced,
    NoPermission,
    AntiTheft,
}

impl Tracking {
    pub fn state(self) -> &'static str {
        match self {
            Self::Moving => "moving",
            Self::Still { .. } => "still",
            Self::Reduced => "reduced",
            Self::NoPermission => "no_permission",
            Self::AntiTheft => "anti_theft",
        }
    }

    /// Unix milliseconds since the device stopped; only with `Still`.
    pub fn since(self) -> Option<i64> {
        match self {
            Self::Still { since } => Some(since),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provider {
    Gps,
    Fused,
    Network,
}

impl Provider {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Gps => "gps",
            Self::Fused => "fused",
            Self::Network => "network",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkType {
    Wifi,
    Mobile,
    None,
}

impl NetworkType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Wifi => "wifi",
            Self::Mobile => "mobile",
            Self::None => "none",
        }
    }
}

/// The first problem of an invalid body; `Display` gives the message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invalid(String);

impl fmt::Display for Invalid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

fn invalid(message: impl Into<String>) -> Invalid {
    Invalid(message.into())
}

/// Parses and validates a batch, or names its first problem.
pub fn parse(bytes: &[u8]) -> Result<Batch, Invalid> {
    let value: Value =
        serde_json::from_slice(bytes).map_err(|_| invalid("body is not valid JSON"))?;
    let Value::Object(body) = value else {
        return Err(invalid("body must be a JSON object"));
    };
    let fixes = list(&body, "fixes")?;
    let samples = list(&body, "samples")?;
    if fixes.is_empty() && samples.is_empty() {
        return Err(invalid("the batch has no fixes and no samples"));
    }
    Ok(Batch {
        fixes: items(fixes, "fixes", read_fix)?,
        samples: items(samples, "samples", read_sample)?,
    })
}

/// The list `name` of the body; an absent list is empty.
fn list<'a>(body: &'a Map<String, Value>, name: &str) -> Result<&'a [Value], Invalid> {
    match body.get(name) {
        None => Ok(&[]),
        Some(Value::Array(items)) if items.len() > MAX_ITEMS => {
            Err(invalid(format!("{name} has more than {MAX_ITEMS} items")))
        }
        Some(Value::Array(items)) => Ok(items),
        Some(_) => Err(invalid(format!("{name} must be a list"))),
    }
}

/// Reads every element of a list in order. The id is read first, and a
/// repeated one is named at its later position.
fn items<'a, T>(
    values: &'a [Value],
    name: &str,
    read: fn(&Fields<'a>, String) -> Result<T, Invalid>,
) -> Result<Vec<T>, Invalid> {
    let mut seen = HashSet::new();
    let mut items = Vec::with_capacity(values.len());
    for (index, value) in values.iter().enumerate() {
        let fields = Fields::at(value, format!("{name}[{index}]"))?;
        let id = fields.get("id", ID_RULE, client_id)?;
        if !seen.insert(id) {
            return Err(fields.problem("id", "repeats an earlier id"));
        }
        items.push(read(&fields, id.to_owned())?);
    }
    Ok(items)
}

/// The fix of a burst at `path`: the rules of a batch fix, without an id.
pub(crate) fn read_burst_fix(value: &Value, path: &str) -> Result<Fix, Invalid> {
    read_fix(&Fields::at(value, path.to_owned())?, String::new())
}

fn read_fix(fields: &Fields<'_>, id: String) -> Result<Fix, Invalid> {
    Ok(Fix {
        id,
        lat: fields.get("lat", "must be a number between -90 and 90", |v| {
            number_in(v, -90.0, 90.0)
        })?,
        lon: fields.get("lon", "must be a number between -180 and 180", |v| {
            number_in(v, -180.0, 180.0)
        })?,
        acc: fields.get("acc", "must be a number greater than or equal to 0", |v| {
            v.as_f64().filter(|acc| *acc >= 0.0)
        })?,
        ts: fields.get("ts", TS_RULE, timestamp)?,
        prov: fields.get("prov", "must be one of gps, fused, network", |v| {
            match v.as_str()? {
                "gps" => Some(Provider::Gps),
                "fused" => Some(Provider::Fused),
                "network" => Some(Provider::Network),
                _ => None,
            }
        })?,
    })
}

fn read_sample(fields: &Fields<'_>, id: String) -> Result<Sample, Invalid> {
    let ts = fields.get("ts", TS_RULE, timestamp)?;
    let battery = fields.object("battery")?;
    let battery_level = battery.get("level", "must be an integer between 0 and 100", |v| {
        integer_in(v, 0, 100)
    })?;
    let charging = battery.get("charging", "must be true or false", Value::as_bool)?;
    let network = fields.object("network")?;
    let network_type = network.get("type", "must be one of wifi, mobile, none", |v| {
        match v.as_str()? {
            "wifi" => Some(NetworkType::Wifi),
            "mobile" => Some(NetworkType::Mobile),
            "none" => Some(NetworkType::None),
            _ => None,
        }
    })?;
    let signal = match (network_type, network.fields.contains_key("signal")) {
        (_, false) => None,
        (NetworkType::None, true) => {
            return Err(network.problem("signal", "must be absent when network.type is none"));
        }
        (_, true) => Some(
            network.get("signal", "must be an integer between -150 and 0", |v| {
                integer_in(v, -150, 0)
            })?,
        ),
    };
    Ok(Sample {
        id,
        ts,
        battery_level,
        charging,
        network_type,
        signal,
        tracking: read_tracking(fields)?,
    })
}

/// The optional `tracking` of a sample: an object with `state`, and `since`
/// only when the state is `still`.
fn read_tracking(sample: &Fields<'_>) -> Result<Option<Tracking>, Invalid> {
    if !sample.fields.contains_key("tracking") {
        return Ok(None);
    }
    let tracking = sample.object("tracking")?;
    let state = tracking.get("state", STATE_RULE, |v| match v.as_str()? {
        s @ ("moving" | "still" | "reduced" | "no_permission" | "anti_theft") => Some(s),
        _ => None,
    })?;
    let has_since = tracking.fields.contains_key("since");
    Ok(Some(match state {
        "still" => Tracking::Still {
            since: tracking.get("since", TS_RULE, timestamp)?,
        },
        _ if has_since => {
            return Err(tracking.problem("since", "must be absent unless tracking.state is still"));
        }
        "moving" => Tracking::Moving,
        "reduced" => Tracking::Reduced,
        "anti_theft" => Tracking::AntiTheft,
        _ => Tracking::NoPermission,
    }))
}

const STATE_RULE: &str = "must be one of moving, still, reduced, no_permission, anti_theft";

pub(crate) const ID_RULE: &str = "must be 1 to 64 characters A-Z, a-z, 0-9, - or _";
pub(crate) const TS_RULE: &str = "must be an integer greater than 0";

pub(crate) fn client_id(value: &Value) -> Option<&str> {
    let id = value.as_str()?;
    let allowed = |byte: &u8| byte.is_ascii_alphanumeric() || *byte == b'-' || *byte == b'_';
    ((1..=64).contains(&id.len()) && id.bytes().all(|byte| allowed(&byte))).then_some(id)
}

fn number_in(value: &Value, min: f64, max: f64) -> Option<f64> {
    value.as_f64().filter(|n| (min..=max).contains(n))
}

fn integer_in(value: &Value, min: i64, max: i64) -> Option<i64> {
    value.as_i64().filter(|n| (min..=max).contains(n))
}

pub(crate) fn timestamp(value: &Value) -> Option<i64> {
    value.as_i64().filter(|ts| *ts > 0)
}

/// A JSON object and its path in the body, for the messages.
struct Fields<'a> {
    fields: &'a Map<String, Value>,
    path: String,
}

impl<'a> Fields<'a> {
    fn at(value: &'a Value, path: String) -> Result<Self, Invalid> {
        match value {
            Value::Object(fields) => Ok(Self { fields, path }),
            _ => Err(invalid(format!("{path} must be an object"))),
        }
    }

    /// The field `name`, accepted by `check`; else names the problem.
    fn get<T>(
        &self,
        name: &str,
        rule: &str,
        check: impl FnOnce(&'a Value) -> Option<T>,
    ) -> Result<T, Invalid> {
        let value = self
            .fields
            .get(name)
            .ok_or_else(|| self.problem(name, "is missing"))?;
        check(value).ok_or_else(|| self.problem(name, rule))
    }

    /// The nested object `name`.
    fn object(&self, name: &str) -> Result<Fields<'a>, Invalid> {
        let value = self
            .fields
            .get(name)
            .ok_or_else(|| self.problem(name, "is missing"))?;
        Fields::at(value, format!("{}.{name}", self.path))
    }

    fn problem(&self, name: &str, rule: &str) -> Invalid {
        invalid(format!("{}.{name} {rule}", self.path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const F1: &str =
        r#"{"id":"fix-0001","lat":40,"lon":-3.0,"acc":12.5,"ts":1700000000000,"prov":"fused"}"#;
    const S1: &str = r#"{"id":"s-1","ts":1700000000000,"battery":{"level":72,"charging":false},"network":{"type":"mobile","signal":-90}}"#;

    fn message(body: &str) -> String {
        parse(body.as_bytes()).unwrap_err().to_string()
    }

    #[test]
    fn a_valid_batch_is_typed_and_unknown_fields_are_ignored() {
        let body = format!(
            r#"{{"fixes":[{F1}],"samples":[{S1},{{"id":"s-2","ts":1,"battery":{{"level":0,"charging":true}},"network":{{"type":"none","ssid":"x"}}}}],"location":1}}"#
        );

        let batch = parse(body.as_bytes()).unwrap();

        assert_eq!(
            batch.fixes,
            [Fix {
                id: "fix-0001".into(),
                lat: 40.0,
                lon: -3.0,
                acc: 12.5,
                ts: 1_700_000_000_000,
                prov: Provider::Fused,
            }]
        );
        assert_eq!(batch.samples[0].signal, Some(-90));
        assert_eq!(batch.samples[0].network_type, NetworkType::Mobile);
        assert_eq!(
            batch.samples[1],
            Sample {
                id: "s-2".into(),
                ts: 1,
                battery_level: 0,
                charging: true,
                network_type: NetworkType::None,
                signal: None,
                tracking: None,
            }
        );
    }

    #[test]
    fn the_body_is_checked_before_its_items() {
        assert_eq!(message("not json"), "body is not valid JSON");
        assert_eq!(message("[]"), "body must be a JSON object");
        assert_eq!(message(r#"{"fixes":null}"#), "fixes must be a list");
        assert_eq!(message("{}"), "the batch has no fixes and no samples");
        let many = vec![F1; MAX_ITEMS + 1].join(",");
        assert_eq!(
            message(&format!(r#"{{"samples":[1],"fixes":[{many}]}}"#)),
            "fixes has more than 500 items"
        );
    }

    #[test]
    fn the_first_problem_is_named_with_its_path() {
        assert_eq!(
            message(r#"{"fixes":[{"lat":91}]}"#),
            "fixes[0].id is missing"
        );
        assert_eq!(
            message(&format!(
                r#"{{"fixes":[{F1},{{"id":"b","lat":91,"lon":181}}]}}"#
            )),
            "fixes[1].lat must be a number between -90 and 90"
        );
        assert_eq!(
            message(&format!(r#"{{"fixes":[{F1}],"samples":[7]}}"#)),
            "samples[0] must be an object"
        );
        assert_eq!(
            message(
                r#"{"samples":[{"id":"s","ts":1,"battery":{"level":1,"charging":true},"network":{"type":"none","signal":null}}]}"#
            ),
            "samples[0].network.signal must be absent when network.type is none"
        );
    }

    #[test]
    fn a_repeated_id_is_named_at_its_later_position() {
        let f2 = F1.replace("fix-0001", "fix-0002");
        assert_eq!(
            message(&format!(r#"{{"fixes":[{f2},{F1},{f2}]}}"#)),
            "fixes[2].id repeats an earlier id"
        );
        assert!(
            parse(
                format!(
                    r#"{{"fixes":[{F1}],"samples":[{}]}}"#,
                    S1.replace("s-1", "fix-0001")
                )
                .as_bytes()
            )
            .is_ok()
        );
    }
}
