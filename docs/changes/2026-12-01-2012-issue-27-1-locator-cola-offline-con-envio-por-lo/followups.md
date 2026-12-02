# Follow-ups of #27

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-02 Replace `Entry`'s two nullable payloads (`fix`/`sample`) with a sealed payload type so `in

Replace `Entry`'s two nullable payloads (`fix`/`sample`) with a sealed payload type so `insert`/`drop`/`remove` don't branch on `entry.fix != null`. File: apps/locator/app/src/main/java/com/jorge/locator/queue/OfflineQueue.kt:13.

## R1-03 Merge the `store(QueuedFix)`/`store(QueuedSample)` overloads and the two `read` branches i

Merge the `store(QueuedFix)`/`store(QueuedSample)` overloads and the two `read` branches into one helper. File: apps/locator/app/src/main/java/com/jorge/locator/queue/OfflineQueue.kt:90.

## R1-04 Inline `newId()` for the fix in `OfflineQueue.add` and rename `firstNew` to `firstSeqOfThi

Inline `newId()` for the fix in `OfflineQueue.add` and rename `firstNew` to `firstSeqOfThisReport`. File: apps/locator/app/src/main/java/com/jorge/locator/queue/OfflineQueue.kt:31.

## R1-06 Consider moving device-ID pre-creation out of `QueueSender.enqueue` (lines 35-39) into `Lo

Consider moving device-ID pre-creation out of `QueueSender.enqueue` (lines 35-39) into `LocatorApplication` start-up, so the sender only handles sending and retries. File: apps/locator/app/src/main/java/com/jorge/locator/queue/QueueSender.kt:13.

## R1-07 Move `DeviceApiAddress` from Connectivity.kt into its own file, DeviceApiAddress.kt, in ap

Move `DeviceApiAddress` from Connectivity.kt into its own file, DeviceApiAddress.kt, in apps/locator/app/src/main/java/com/jorge/locator/queue/.

## R1-08 Where possible, limit direct file inspection in DiscardTest to the single 'not stored' ass

Where possible, limit direct file inspection in DiscardTest to the single 'not stored' assertion and check everything else through server traffic and `reopen()`. File: apps/locator/app/src/test/java/com/jorge/locator/queue/DiscardTest.kt.

## R2-01 Problem:** the two `store` overloads in `apps/locator/app/src/main/java/com/jorge/locator/

**Problem:** the two `store` overloads in `apps/locator/app/src/main/java/com/jorge/locator/queue/OfflineQueue.kt` (lines ~91 and ~98) and `read` repeat file naming and insert logic.

**Suggested work:** extract one private helper (or a sealed `Queued` type) so naming and insert live in one place.

## R2-02 Problem:** `Entry` in `apps/locator/app/src/main/java/com/jorge/locator/queue/OfflineQueue

**Problem:** `Entry` in `apps/locator/app/src/main/java/com/jorge/locator/queue/OfflineQueue.kt:13` carries two nullable payloads and its kind is re-derived in `insert`, `drop` and `remove`.

**Suggested work:** give `Entry` an explicit kind (sealed subclass) holding its payload and target set.

## R2-03 Problem:** `DeviceApiAddress` is declared in `apps/locator/app/src/main/java/com/jorge/loc

**Problem:** `DeviceApiAddress` is declared in `apps/locator/app/src/main/java/com/jorge/locator/queue/Connectivity.kt:12`, unrelated to connectivity.

**Suggested work:** move it to its own `DeviceApiAddress.kt`.
