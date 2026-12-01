# Follow-ups of #26

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 Remove unused imports `android.Manifest` (line 3) and `android.content.pm.PackageManager`

Remove unused imports `android.Manifest` (line 3) and `android.content.pm.PackageManager` (line 9) from `apps/locator/app/src/main/java/com/jorge/locator/LocationService.kt`.

## R1-02 Move `Context.hasLocationPermission()` out of `service/PlayServicesLocationSource.kt` (lin

Move `Context.hasLocationPermission()` out of `service/PlayServicesLocationSource.kt` (line 40) into its own file, e.g. `service/Permissions.kt`, because PlatformLocationSource and LocationService also use it.

## R1-03 Consider replacing `Network.type: String` in `location/Report.kt` (line 9) with an enum `N

Consider replacing `Network.type: String` in `location/Report.kt` (line 9) with an enum `NetworkType { WIFI, MOBILE, NONE }` that carries a wire name. This needs Fakes.kt in the tests to be updated.
