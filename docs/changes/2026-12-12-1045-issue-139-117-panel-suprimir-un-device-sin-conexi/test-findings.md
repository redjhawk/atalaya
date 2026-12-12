# Blocking review findings about the tests (round 1)

## R1-01 [spec] `apps/locator/app/src/test/java/com/jorge/locator/queue/DeletedDeviceTest.kt:108`

TC-205 says 'the only paths are /telemetry/dev-a, ...'. The assertion accepts any path matching ^/telemetry/<any id>$, so a wrong implementation that posted to another device's telemetry route (e.g. /telemetry/dev-b) would still pass. Suggested fix: assert paths == listOf("/telemetry/<the harness device id>") exactly.

Triage: DeletedDeviceTest.kt:108 accepts any id matching the contract regex, so posting to another device's telemetry route (e.g. /telemetry/dev-b) passes; the test does not prove TC-205's 'route of this device'.

