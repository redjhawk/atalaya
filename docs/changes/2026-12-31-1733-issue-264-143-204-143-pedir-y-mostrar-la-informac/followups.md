# Follow-ups of #264

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 In `apps/locator/app/src/main/java/com/jorge/locator/deviceinfo/DeviceInfo.kt:59`, `object

In `apps/locator/app/src/main/java/com/jorge/locator/deviceinfo/DeviceInfo.kt:59`, `objectOf` dispatches on runtime type and quietly ignores unsupported types. Consider `buildJsonObject` with typed `put` calls for non-null values.

## R1-02 In `DeviceInfo.kt:77`, replace the `simId` lambda with a named private function `simText(i

In `DeviceInfo.kt:77`, replace the `simId` lambda with a named private function `simText(inserted, read)`.

## R1-03 In `DeviceInfo.kt:92,123`, give the 15_000 ms timeout and the 200/201 accepted codes named

In `DeviceInfo.kt:92,123`, give the 15_000 ms timeout and the 200/201 accepted codes named constants. In `safely` (line 52), rename the unused `e` to `_`.

## R1-04 In `apps/locator/app/src/main/java/com/jorge/locator/deviceinfo/AndroidDeviceInfoSource.kt

In `apps/locator/app/src/main/java/com/jorge/locator/deviceinfo/AndroidDeviceInfoSource.kt:52`, put one constant set per generation, or one branch per line, so the mapping is easier to scan.
