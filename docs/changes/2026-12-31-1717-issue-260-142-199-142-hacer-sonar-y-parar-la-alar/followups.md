# Follow-ups of #260

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-02 Consider an enum for `ReportOutcome.Taken.status` in `apps/locator/app/src/main/java/com/j

Consider an enum for `ReportOutcome.Taken.status` in `apps/locator/app/src/main/java/com/jorge/locator/alarm/Alarm.kt:58` once later #142 use cases consume it.

## R1-03 Add a comment in `apps/locator/app/src/main/java/com/jorge/locator/alarm/Alarm.kt:73` that

Add a comment in `apps/locator/app/src/main/java/com/jorge/locator/alarm/Alarm.kt:73` that the connectivity callback never fires during construction.

## R1-04 Consider making `keptCount()` in `apps/locator/app/src/main/java/com/jorge/locator/alarm/A

Consider making `keptCount()` in `apps/locator/app/src/main/java/com/jorge/locator/alarm/Alarm.kt:105` internal.

## R1-05 Simplify the `report` signature near `apps/locator/app/src/main/java/com/jorge/locator/ala

Simplify the `report` signature near `apps/locator/app/src/main/java/com/jorge/locator/alarm/Alarm.kt:112` to take the serialised report.
