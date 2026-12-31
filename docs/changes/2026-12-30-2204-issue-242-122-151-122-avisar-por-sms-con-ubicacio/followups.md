# Follow-ups of #242

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-02 Fold the SMS and call UPDATE statements in `store_outcome` (server/src/anti_theft_alerts.r

Fold the SMS and call UPDATE statements in `store_outcome` (server/src/anti_theft_alerts.rs ~753) into one helper over a fixed column prefix.

## R1-03 Consider enums with as_str/parse for alert statuses, event types and reasons in server/src

Consider enums with as_str/parse for alert statuses, event types and reasons in server/src/anti_theft_alerts.rs (checked_status, store_outcome, read_alerts).

## R1-04 Use `ok_or_else` instead of `ok_or(format!(...))` at server/src/anti_theft_alerts.rs:647.

Use `ok_or_else` instead of `ok_or(format!(...))` at server/src/anti_theft_alerts.rs:647.

## R1-05 Add a comment in server/src/anti_theft_alerts.rs near parse_numbers (~132) explaining that

Add a comment in server/src/anti_theft_alerts.rs near parse_numbers (~132) explaining that panel-facing messages are Spanish and device API errors English.
