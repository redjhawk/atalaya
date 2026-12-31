# Issue #217 [#214 › #215] Update the test helper path in the agent test suite technical spec

**Problem:** `docs/specifications/agent-test-suite/technical.md:72` names `agent/tests/support.inc`, but the file is now `agent/tests/support.sh`.

**Work:** replace the path with `agent/tests/support.sh`.

**If left as is:** The technical specification points to a file that does not exist, misleading the next agent or maintainer who reads it to change the test helpers.

Part of #215. From review finding R2-01 on #216 (`docs/changes/2026-12-24-1011-issue-215-214-ejecutar-los-falsos-de-los-tests-de/followups.md`).

## Comments by trusted authors

