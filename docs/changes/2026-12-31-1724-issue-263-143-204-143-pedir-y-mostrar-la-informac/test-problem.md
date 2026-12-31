# Test problem

`server/tests/contact_sync.rs::tc_015_the_schema_has_only_the_known_tables` fails with this change, and the
implementation cannot fix it.

- The technical specification (`docs/specifications/device-info/technical.md`, "Persistence and migration") requires
  migration `20261231100000_device_info.sql` creating the tables `device_info_requests` and `device_info_replies`.
- The test asserts the exact set of tables in the schema and does not list those two, so it fails:
  `left` has `device_info_replies`, `device_info_requests`; `right` does not.
- The file matches `^server/tests/.*\.rs$`, so the factory restores it to the TDD red commit after the developer stage;
  an edit by this stage is lost.

Fix needed in the tests stage: add `"device_info_replies"` and `"device_info_requests"` to the `expected` set of that
test (as was done for the other existing tests listed in the technical specification's "Existing tests" paragraph).
Every other test of the suite passes with the current implementation.
