# Blocking review findings (round 1)

## R1-01 [spec] `server/src/anti_theft_alerts.rs:569`

Contract §2: a result element has 'exactly these keys, with at least one of sms and call', where sms/call is an optional *status object*, and a '400' is due for 'a missing, extra or wrongly typed key'. `ResultBody.sms`/`call` are `#[serde(default)] Option<StatusBody>`, so `"sms": null` deserialises as absent and is accepted (e.g. `{"name":..,"number":..,"sms":null,"call":{...}}` returns 200). A null is a wrongly typed key and must be rejected with `400 invalid result: ...`. Suggested fix: use a custom deserializer that distinguishes absent from null (e.g. `Option<Option<StatusBody>>` with `deserialize_with` and reject `Some(None)`), and add a test case for `sms: null`.

Triage: ResultBody.sms/call are `#[serde(default)] Option<StatusBody>` (anti_theft_alerts.rs:567-571), so `"sms": null` is accepted as absent, while the contract requires 400 for a wrongly typed key and defines sms/call as status objects.

