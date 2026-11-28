Category: prerequisites

# Tests stage of #17 blocked: #12, #16 and #14 are not merged

The issue is "Blocked by #14, #16". The technical specification
(`docs/specifications/command-websocket/technical.md`, "Prerequisites" and manual follow-up 1) says
that #12, #16 and #14 must be merged into `main`, and `main` merged into `ai-dev/issue-17`, before
the tests stage. If they are not, the tests stage writes this file and **does not re-create their
tables, routes or helpers**.

State checked on 2026-11-28:

- `origin/main` and this branch end at `1a0d0c4` (skeleton #24 plus factory docs). `server/src/` has
  only `config.rs`, `lib.rs` and `main.rs`. `server/migrations/` is empty. `server/tests/` has only
  `config.rs` and `health.rs`.
- The branches `origin/ai-dev/issue-12`, `origin/ai-dev/issue-14` and `origin/ai-dev/issue-16` exist
  but are not merged into `main`.

What the tests of this change need and cannot get without the prerequisites:

- #12 (PR #36): `devices` and `fixes` tables, `POST /telemetry/{device}` (TC-002 compares every `401`
  with it), the `device add` / `set-fingerprint` / `revoke` CLI (TC-002, TC-014 to TC-016),
  `device_router(pool, fingerprint_header)`, and `server/tests/common/mod.rs` (`Db`, `Cli`,
  `RunningServer`, `ServerProcess`, `send`, `fix_request`, `FP_A`/`FP_B`/`FP_C`, `default_header`).
- #16: the `commands` table, `identity.rs` (`DeviceState`, `Identity`, `authenticate`,
  `unauthorized`, `database_unavailable`), `commands.rs` (`refresh`, `query`, `ack`), the routes
  `POST /locations/{device}/refresh`, `GET /commands/{device}`, `POST /commands/{device}/ack`, and
  their helpers (`refresh_request`, `commands_request`, `ack_request`, `seed_command`, `send_full`).
  Almost every test case reads command state through these routes.
- #14: the map page, `locations.rs`, `panel_assets.rs`, `server/static/` and the browser driver
  `server/tests/browser/mod.rs` (TC-040 to TC-051).

To resume: merge #12, #16 and #14 into `main`, merge `main` into `ai-dev/issue-17`, and run the
`tests` stage again. No test files or stubs were written in this run.

Attempt 2 (same day): the state is unchanged (`origin/main` still at `1a0d0c4`; `ai-dev/issue-12`,
`-14` and `-16` are not ancestors of this branch), and there is no owner comment telling the stage to
go ahead. The `tests` stage does not read `blocked.md`, so `gate_red` stops the run with
"no test file changed". That message comes from this block, not from a missing piece of work:
writing the tests now would mean re-creating #12/#16/#14's tables, routes and test helpers, which the
technical specification forbids, and those copies would conflict with the real ones when they merge.
