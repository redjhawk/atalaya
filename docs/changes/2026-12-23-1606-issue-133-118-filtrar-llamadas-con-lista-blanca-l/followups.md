# Follow-ups of #133

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 Emergency return window starts at dial time, not at call end

Issue: https://github.com/redjhawk/atalaya/issues/196

**Problem:** `CallScreener.decide()` (`apps/locator/app/src/main/java/com/jorge/locator/calls/CallScreener.kt:58`) opens the 5-minute return window when the outgoing emergency call is screened, so calls longer than 5 minutes leave no window after hang-up (FR-CALLSCREEN-011).

**Suggested work:** owner decides between a permission-free platform signal for call end (if one exists), a longer window from dial time, or amending FR-CALLSCREEN-011; add a test for an emergency call longer than 5 minutes.

**If left as is:** After an outgoing emergency call longer than 5 minutes, a callback from emergency services is rejected by the locator when the restriction is active (only the platform's own emergency-callback handling protects it).

## R1-02 Number normalization covers only six regions and one national length each

Issue: https://github.com/redjhawk/atalaya/issues/197

**Problem:** `NUMBERING` in `apps/locator/app/src/main/java/com/jorge/locator/calls/PhoneNumbers.kt:6` knows only six regions with a fixed national length.

**Suggested work:** add a phone-number library (human adds the `libs.versions.toml` entry) or restrict accepted regions on the server and document it; add tests for an unsupported region and variable-length national numbers.

**If left as is:** With a policy whose default_region is outside ES/FR/PT/GB/US/CA, or with valid national numbers of non-standard length (e.g. some GB numbers), every national number has no normalized form and all such calls are blocked while the restriction is active, including allowed contacts.

## R1-03 `CallScreener.emergencyCallStarted()` (`CallScreener.kt:87`) and the `emergencyActive` fla

`CallScreener.emergencyCallStarted()` (`CallScreener.kt:87`) and the `emergencyActive` flag are never used in production; wire them or remove them when the return-window issue is resolved.

## R1-04 Rename `emergencyCallEnded()` call site in `decide()` (`CallScreener.kt:58`) or add a comm

Rename `emergencyCallEnded()` call site in `decide()` (`CallScreener.kt:58`) or add a comment pointing to the limitation, since the window opens at screening time.

## R1-05 Move `roleHeld` (`CallScreener.kt:96`) next to the other public members, or pass `CallRole

Move `roleHeld` (`CallScreener.kt:96`) next to the other public members, or pass `CallRole` directly where it is used.

## R1-06 Import `kotlinx.coroutines.CancellationException` in `CallPolicies.kt:28` instead of the i

Import `kotlinx.coroutines.CancellationException` in `CallPolicies.kt:28` instead of the inline qualified name.
