# Follow-ups of #224

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 Problem:** `device_status` nests acquire, match and a double `map` (`server/src/anti_theft

**Problem:** `device_status` nests acquire, match and a double `map` (`server/src/anti_theft.rs:436-447`).

**Suggested work:** use an async block or a small helper with `?` and map the row once.

## R1-02 Problem:** `vigente` returns a bare `(i64, i64)` tuple, so the fields are easy to swap (`s

**Problem:** `vigente` returns a bare `(i64, i64)` tuple, so the fields are easy to swap (`server/src/anti_theft.rs:117-121`).

**Suggested work:** return a small struct with named `id` and `ends_at` fields (derive `sqlx::FromRow`).
