# Follow-ups of #215

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-02 TC-017 (`agent/tests/run.sh:402`) stubs `grep` when running as root. Consider skipping the

TC-017 (`agent/tests/run.sh:402`) stubs `grep` when running as root. Consider skipping the unreadable-file case as root and relying on an explicit grep-error case.

## R1-03 TC-018/TC-019 (`agent/tests/run.sh:413`) redefine `grep`; add a comment stating the intent

TC-018/TC-019 (`agent/tests/run.sh:413`) redefine `grep`; add a comment stating the intentional coupling to scan calling grep by name.

## R1-04 Extract an `expect_hit <check> <file> <line> <label>` helper for the repeated copy_module/

Extract an `expect_hit <check> <file> <line> <label>` helper for the repeated copy_module/plant/check/drop_copy sequence in `agent/tests/run.sh` around line 323.

## R1-05 Prefix the variables in `scan` and `use_fakes_as_functions` (`agent/tests/support.inc`) or

Prefix the variables in `scan` and `use_fakes_as_functions` (`agent/tests/support.inc`) or run their bodies in subshells to avoid leaking globals; clarify the `<find tests...>` usage line.

## R2-01 Update the test helper path in the agent test suite technical spec

Issue: https://github.com/redjhawk/atalaya/issues/217

**Problem:** `docs/specifications/agent-test-suite/technical.md:72` names `agent/tests/support.inc`, but the file is now `agent/tests/support.sh`.

**Work:** replace the path with `agent/tests/support.sh`.

**If left as is:** The technical specification points to a file that does not exist, misleading the next agent or maintainer who reads it to change the test helpers.
