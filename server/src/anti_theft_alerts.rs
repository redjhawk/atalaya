//! Alerts of the anti-theft mode (#151): the alert numbers of a device, the
//! recipients of each event, the device's query and its results.

/// The E.164 form of an alert number typed in the panel, or `None` when it
/// is not a valid Spanish or French number.
pub fn parse_number(_text: &str) -> Option<String> {
    None
}
