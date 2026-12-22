# No automated tests

This change only adds an optional FDN hardening section to `docs/OPERATIONS.md`. No component code changes, so there is
no behaviour of the locator (the component of this run) to test. TC-011 requires that no file under `apps/locator/`,
`server/` or `agent/` changes, so adding a JVM test under `apps/locator/app/src/test/` would itself break that case,
and a locator unit test reading a repository document would not test the locator.

TC-001 to TC-013 are content checks on `docs/OPERATIONS.md` and on the diff against `main`. The review stage applies them
as a reviewer checklist, as `testcases.md` allows.
