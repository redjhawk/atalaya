# Follow-ups of #197

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 In `apps/locator/app/src/main/java/com/jorge/locator/calls/PhoneNumbers.kt:45`, catch `Num

In `apps/locator/app/src/main/java/com/jorge/locator/calls/PhoneNumbers.kt:45`, catch `NumberParseException` instead of `Exception` and rename the unused variable to `_`. Keep the 'never throws' contract.
