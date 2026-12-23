No red test is possible for the `locator` side of #117: the contract (`docs/specifications/device-deletion/contract.md`) and `testcases.md` state that the Android app needs no change. The device API now rejects a deleted device the same way it already rejects an unenrolled one, and the app already handles that.

The tests for TC-201 to TC-206 (`queue/DeletedDeviceTest.kt`, `commands/DeletedDeviceChannelTest.kt`) are regression and contract tests of behaviour that already exists, so they pass on the base branch by design. R1-01 is fixed: TC-205 now checks the exact path `/telemetry/<this device id>`.

Any test that failed before an implementation would have to require a change that the contract rules out. The gate that requires red tests does not apply to this change.
