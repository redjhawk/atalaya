# Follow-ups of #267

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 Problem:** each entry shows the burst id (`server/static/captures.js:83`), which FR-BURSTP

**Problem:** each entry shows the burst id (`server/static/captures.js:83`), which FR-BURSTPANEL-013 does not ask for.

**Work:** remove the line, or have the owner add the id to FR-BURSTPANEL-013.

## R1-02 Problem:** `BurstRow` in `server/src/burst_panel.rs:43` is an 8-field positional tuple.

**Problem:** `BurstRow` in `server/src/burst_panel.rs:43` is an 8-field positional tuple.

**Work:** use a named struct deriving `sqlx::FromRow`.

## R1-04 Problem:** the `photo` and `audio` builders in `server/static/captures.js:47` repeat the s

**Problem:** the `photo` and `audio` builders in `server/static/captures.js:47` repeat the same structure.

**Work:** extract a shared `fileBlock` helper.
