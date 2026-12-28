# Follow-ups of #243

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-02 Problem:** `AlertTexts.sms` takes an unused `endsAtMs` with `@Suppress("UNUSED_PARAMETER")

**Problem:** `AlertTexts.sms` takes an unused `endsAtMs` with `@Suppress("UNUSED_PARAMETER")` (`apps/locator/app/src/main/java/com/jorge/locator/alerts/AlertTexts.kt:17`).
**Suggested work:** drop the parameter, update `AlertEngine.round` and `AlertTextsTest` callers together.

## R1-03 Problem:** result statuses "sent", "failed", "done" are inline literals while "not_sent_of

**Problem:** result statuses "sent", "failed", "done" are inline literals while "not_sent_offline" is a named constant (`apps/locator/app/src/main/java/com/jorge/locator/alerts/AlertEngine.kt:243`).
**Suggested work:** name them all as constants or one enum.
