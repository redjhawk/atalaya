# Follow-ups of #196

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 Make `dir` a plain constructor parameter in `apps/locator/app/src/main/java/com/jorge/loca

Make `dir` a plain constructor parameter in `apps/locator/app/src/main/java/com/jorge/locator/calls/ReturnWindowStore.kt:7`.

## R1-02 Consider collapsing the double error handling around `ReturnWindowStore` in `CallScreener.

Consider collapsing the double error handling around `ReturnWindowStore` in `CallScreener.kt:80-100` (keep one layer or narrow the catch), keeping screening fail-safe for emergency calls.
