# Blocked: tests stage for #15

The technical specification (`docs/specifications/device-status/technical.md`, "Prerequisite: #12,
#13 and #14 merged first") requires this stage to stop when the branch lacks the changes it builds on.
Branch `ai-dev/issue-15` (from `main`) lacks every one of them:

| Missing | Delivered by | Needed for |
| --- | --- | --- |
| `server/src/telemetry.rs` with batch intake (`POST /telemetry/{device}`, `fixes` + `samples`) | #12 (PR #36), #13 | Every integration case: telemetry is the only way to create a last contact and samples (TC-002 – TC-017). |
| `devices` table with `fingerprint` and `last_contact`, `fixes` table, enrolment and revocation CLI | #12 | Enrolling and revoking `dev-ejemplo-1` / `dev-ejemplo-2` (all cases; TC-007, TC-013). |
| Samples table migration (`server/migrations/` holds only `.gitkeep`) | #13 | The `sample` part of the status; the index migration of TS-STATUS-019 builds on it. |
| `device_router(pool, fingerprint_header)` | #12 | Today `device_router(pool)` has no fingerprint header and only `/healthz`; the identity rejections of TC-013 and TC-017 cannot be expressed. |
| `server/tests/common/mod.rs` (`Db`, `Cli`, `ServerProcess`, `free_port`, `request`, `send`, `now_ms`, `HEADER`) | #12 | Test fixtures named by the technical specification. |
| `GET /locations/{device}` | #14 | TC-012, TC-016. |
| `GET /map/{device}`, `server/static/map.html`, `map.js`, `map.css`, `server/src/panel_assets.rs` | #14 | Every browser case (TC-001, TC-018 – TC-027). |
| `server/tests/browser/mod.rs` (headless browser driver) | #14 | Every browser case; `server/Cargo.toml` has no browser crate, so the driver of #14 is the only way to drive a browser without a new dependency. |

Writing these tests now would mean re-creating the tables, routes, page and helpers of #12, #13 and
#14 as stubs, which the technical specification forbids ("They never re-create those tables, routes,
pages or helpers") and which would conflict with those branches when they merge.

## What unblocks it

Manual follow-up 1 of the technical specification:

1. Merge #12 (PR #36), then #13 (its factory run is stopped at the specification with open
   questions), then #14 into `main`.
2. Update `ai-dev/issue-15` from `main`.
3. Re-run the tests stage. If #13's sample table names differ from those the technical specification
   assumes, the tests stay unaffected (they go through the HTTP interfaces only).

No test files or production stubs were written in this run.

## Attempt 2

Nothing has changed. `origin/main` is still `1a0d0c4` and contains none of #12, #13 or #14. Their
state today:

- #12 (`ai-dev/issue-12`, PR #36): implemented and reviewed, not merged.
- #13 (`ai-dev/issue-13`): stopped at the functional specification with open questions
  (`questions.md`). There is no batch intake and no samples table on any branch, so the batch body
  and the `sample` part of the status cannot be exercised even with #12 merged.
- #14 (`ai-dev/issue-14`): stopped at its own tests stage, blocked on #12 for the same reason. The
  map page, `GET /locations/{device}` and the browser driver `server/tests/browser/mod.rs` do not
  exist yet.

The `gate_red` failure ("no test file changed") follows from this block. It is not a defect in the
tests to fix. To pass the gate now, this change would have to re-create #12's tables, CLI, route and
helpers, invent #13's batch format and samples table, and build #14's page and a browser driver. A
browser driver would also need a crate that `server/Cargo.toml` does not have. The technical
specification forbids all of this, and it would conflict with those branches.

The tests stage has no `blocked.md` path in the pipeline, so the owner has to unblock it. In order:

1. Merge PR #36 (#12).
2. Answer #13's questions and run #13 through to merge.
3. Re-run #14 from `tests` and merge it.
4. Re-run this issue from the `tests` stage.

No test files or production stubs were written in this attempt either.
