# Issue #224 [#122 › #145] Single source for the vigente anti-theft query

**Problem:** `server/src/anti_theft.rs:123` (`vigente`) and `:437` (`device_status`) each contain the SQL `device_id = ? AND ended_at IS NULL AND ends_at > ?`.

**Work:** Write one helper that returns the vigente row (or its `ends_at`) and use it in both places.

**If left as is:** If someone edits the vigente rule in one copy only, device_status will report a different anti-theft state than the rest of the module.

Part of #145. From review finding R1-01 on #223 (`docs/changes/2026-12-25-2342-issue-145-122-registrar-el-ciclo-del-modo-antirro/followups.md`).

## Comments by trusted authors

