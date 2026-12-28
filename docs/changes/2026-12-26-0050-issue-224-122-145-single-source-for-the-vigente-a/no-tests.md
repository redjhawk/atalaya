# No failing tests for #224

This change is an internal refactoring with no new behaviour (issue #224, `testcases.md`: "Internal refactoring with no
new behaviour"). It removes the duplicated SQL condition `device_id = ? AND ended_at IS NULL AND ends_at > ?` from
`vigente` and `device_status` in `server/src/anti_theft.rs` by moving it to one helper. Both copies already apply the
same rule on the base branch, so no test that goes through the public routes can fail before the refactoring: a
failing test would mean the refactoring changes behaviour, which the issue forbids.

The test cases TC-001 to TC-013 are written anyway in `server/tests/anti_theft_vigente.rs` as characterization tests.
They pass on the base branch and must keep passing after the refactoring; together with the existing
`server/tests/anti_theft.rs` and `server/tests/anti_theft_expiry.rs`, they prove that the panel and the device API
keep agreeing on vigente (FR-ANTITHEFT-032). The red phase does not apply to this change.
