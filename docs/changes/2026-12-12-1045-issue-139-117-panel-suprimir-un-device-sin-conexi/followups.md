# Follow-ups of #139

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-02 Simplify the expected list in `rejectedKeepsQueue` (apps/locator/app/src/test/java/com/jor

Simplify the expected list in `rejectedKeepsQueue` (apps/locator/app/src/test/java/com/jorge/locator/queue/DeletedDeviceTest.kt:21): make `values()` return only fixes and samples instead of dropping `count()`.

## R1-03 Merge `contractAnswerKeepsQueue` and `rejectedKeepsQueue` in apps/locator/app/src/test/jav

Merge `contractAnswerKeepsQueue` and `rejectedKeepsQueue` in apps/locator/app/src/test/java/com/jorge/locator/queue/DeletedDeviceTest.kt:112 into one helper taking the response.

## R1-05 In apps/locator/app/src/test/java/com/jorge/locator/commands/DeletedDeviceChannelTest.kt:1

In apps/locator/app/src/test/java/com/jorge/locator/commands/DeletedDeviceChannelTest.kt:122, assert the expected routes were actually used (not only an allow-list), use the result of the `waitFor` poll, and keep the test to one behaviour.

## R1-06 Replace mixed-type List<Any>/Pair assertions in apps/locator/app/src/test/java/com/jorge/l

Replace mixed-type List<Any>/Pair assertions in apps/locator/app/src/test/java/com/jorge/locator/commands/DeletedDeviceChannelTest.kt:98 and :104 with separate assertEquals calls.

## R1-07 Move `side.all.forEach { runCatching { it.close(1001, null) } }` from test bodies (Deleted

Move `side.all.forEach { runCatching { it.close(1001, null) } }` from test bodies (DeletedDeviceChannelTest.kt:118, :134) into the @After cleanup.
