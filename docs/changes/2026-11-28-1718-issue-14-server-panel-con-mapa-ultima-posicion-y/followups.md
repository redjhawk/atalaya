# Follow-ups of #14

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 Problem:** `fn database_unavailable()` is duplicated in `server/src/locations.rs:109` and 

**Problem:** `fn database_unavailable()` is duplicated in `server/src/locations.rs:109` and `server/src/telemetry.rs:208` (and the same body text appears in the health check, `server/src/lib.rs:74`).

**Suggested work:** keep one `pub(crate) fn database_unavailable() -> Response` in `lib.rs` (or a small shared module) and call it from both handlers.

## R1-02 Problem:** `server/tests/map_page.rs:199` uses the magic number `26` (Linux ETXTBSY), and 

**Problem:** `server/tests/map_page.rs:199` uses the magic number `26` (Linux ETXTBSY), and the 50-try retry loop only calls `std::thread::yield_now()`, so it can exhaust its tries almost at once.

**Suggested work:** in the next tests round, add `const ETXTBSY: i32 = 26;` and sleep a few milliseconds between tries (or retry until `DEADLINE`).

## R1-03 Problem:** `server/tests/map_page.rs:162-219` adds a second server launcher and drop guard

**Problem:** `server/tests/map_page.rs:162-219` adds a second server launcher and drop guard next to `Cli::start_server`/`ServerProcess` in `server/tests/common/mod.rs`.

**Suggested work:** let the common `Cli` builder take a binary path and reuse `start_server`/`ServerProcess` in TC-014.

## R1-04 Problem:** TC-027 (`server/tests/map_page.rs:271-280`) checks generic needles (`from`, `to

**Problem:** TC-027 (`server/tests/map_page.rs:271-280`) checks generic needles (`from`, `to`, `400`, `404`, `503`) that the README already contained before this change, so only the two route needles carry the check.

**Suggested work:** in the next tests round, search for strings unique to the new sections, such as the headings `GET /locations/{device}` and `GET /map/{device}`, `unknown device` and `invalid range`.
