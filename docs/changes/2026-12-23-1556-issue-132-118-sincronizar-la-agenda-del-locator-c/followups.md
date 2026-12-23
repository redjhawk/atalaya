# Follow-ups of #132

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-02 Duplicated default region `"ES"`: `DEFAULT_REGION` in `apps/locator/app/src/main/java/com/

Duplicated default region `"ES"`: `DEFAULT_REGION` in `apps/locator/app/src/main/java/com/jorge/locator/contacts/SyncStore.kt:58` and `FALLBACK_REGION` in `PhoneNumbers.kt`. Keep one constant and reuse it.

## R1-03 Move the anonymous `ContactsNetwork` in `apps/locator/app/src/main/java/com/jorge/locator/

Move the anonymous `ContactsNetwork` in `apps/locator/app/src/main/java/com/jorge/locator/LocatorApplication.kt:95` into a named class in the contacts package, or extract a helper for the repeated `sendingApi()`/`deviceId()` null-check.

## R2-01 In `apps/locator/app/src/main/java/com/jorge/locator/contacts/ContactSync.kt:85-100` (`set

In `apps/locator/app/src/main/java/com/jorge/locator/contacts/ContactSync.kt:85-100` (`settle`), a FAILED outcome with `debouncePending` skips the `backoffMs` doubling. Either double `backoffMs` before the early return or add a comment stating it is intended.
