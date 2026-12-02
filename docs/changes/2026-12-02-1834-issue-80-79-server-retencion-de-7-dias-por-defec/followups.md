# Follow-ups of #80

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 Document 7-day default retention in OPERATIONS.md

Issue: https://github.com/redjhawk/atalaya/issues/92

**Problem:** `docs/OPERATIONS.md` does not mention retention, although issue #80 (rule 2) requires it to say 7 days.

**Work:** In the configuration/deployment section, add that fixes and samples are kept 7 days (168 h) by default and that `ATALAYA_RETENTION_HOURS` (1 to 87600) changes this.

**If left as is:** Operators reading OPERATIONS.md will not learn that fixes and samples are purged after 7 days by default, which leaves rule 2 of issue #80 unmet.

## R1-02 Add `const DEFAULT_RETENTION_HOURS: u64 = 168;` next to `MAX_RETENTION_HOURS` in `server/s

Add `const DEFAULT_RETENTION_HOURS: u64 = 168;` next to `MAX_RETENTION_HOURS` in `server/src/config.rs` (~line 119) and use it for the default.

## R1-03 In `server/tests/retention.rs` (lines ~226 and 238), use `T_MINUS_144H` instead of the raw

In `server/tests/retention.rs` (lines ~226 and 238), use `T_MINUS_144H` instead of the raw `1_767_528_000_000` literals.

## R1-04 Move a shared `PINNED_24H` override into the common test support module and use it in `ser

Move a shared `PINNED_24H` override into the common test support module and use it in `server/tests/retention.rs` (~line 75), `retention_server.rs` and `retention_binary.rs`.

## R1-05 In `server/tests/retention_readme.rs` (~line 48), limit the `24 hours` absence check to th

In `server/tests/retention_readme.rs` (~line 48), limit the `24 hours` absence check to the retention row, or drop it in favour of the TC-020 row assertion.
