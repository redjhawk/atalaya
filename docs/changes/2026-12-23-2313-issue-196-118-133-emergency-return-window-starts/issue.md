# Issue #196 [#118 › #133] Emergency return window starts at dial time, not at call end

**Problem:** `CallScreener.decide()` (`apps/locator/app/src/main/java/com/jorge/locator/calls/CallScreener.kt:58`) opens the 5-minute return window when the outgoing emergency call is screened, so calls longer than 5 minutes leave no window after hang-up (FR-CALLSCREEN-011).

**Suggested work:** owner decides between a permission-free platform signal for call end (if one exists), a longer window from dial time, or amending FR-CALLSCREEN-011; add a test for an emergency call longer than 5 minutes.

**If left as is:** After an outgoing emergency call longer than 5 minutes, a callback from emergency services is rejected by the locator when the restriction is active (only the platform's own emergency-callback handling protects it).

Part of #133. From review finding R1-01 on #195 (`docs/changes/2026-12-23-1606-issue-133-118-filtrar-llamadas-con-lista-blanca-l/followups.md`).

## Comments by trusted authors

