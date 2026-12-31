# No automated tests: issue #217

The change corrects one path in `docs/specifications/agent-test-suite/technical.md` (documentation only). No file under `agent/` changes, so `agent/tests/run.sh` has no behaviour to test.

TC-001 to TC-004 are document and repository checks, verified at review by:

- TC-001: `agent/tests/support.sh` appears in the helper bullet of `technical.md`.
- TC-002: `support.inc` has 0 matches in `technical.md`.
- TC-003: `agent/tests/support.sh` exists and `agent/tests/support.inc` does not.
- TC-004: `git diff` against the base branch shows only that line changed, and nothing under `agent/`.
