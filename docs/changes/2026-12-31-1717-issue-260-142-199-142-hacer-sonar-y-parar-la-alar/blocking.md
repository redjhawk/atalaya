# Blocking review findings (round 1)

## R1-01 [spec] `apps/locator/app/src/main/java/com/jorge/locator/alarm/Alarm.kt:91`

TC-116/TC-118 (FR-ALARM-029): a kept report is 'resent when the command connection opens or the network returns' and 'sent after enrolment completes'. `AlarmReports.flush()` is documented for exactly that, but nothing in `src/main` constructs `AlarmReports` or calls `flush()` (grep finds `AlarmReports` only in Alarm.kt): no hook on CommandChannel open or on enrolment completion. Only the connectivity callback would resend, so a report kept because the device was not enrolled stays on disk until a network change happens. Suggested fix: wire `AlarmReports` where the other device-API clients are built (mutual TLS client, api/deviceId providers, files dir) and call `flush()` when the command connection opens and when enrolment completes.

Triage: Confirmed: AlarmReports is never constructed in src/main and nothing calls its flush() on command connection open or enrolment completion, so FR-ALARM-029 (TC-116/TC-118) is unmet in the running app.

