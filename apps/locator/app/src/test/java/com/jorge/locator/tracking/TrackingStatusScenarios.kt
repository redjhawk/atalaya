package com.jorge.locator.tracking

import com.jorge.locator.foreground.BOOT
import com.jorge.locator.foreground.SHELL
import com.jorge.locator.foreground.StartIntent
import com.jorge.locator.queue.json
import com.jorge.locator.queue.status
import kotlinx.serialization.json.JsonElement

// The runs of the #86 test cases (TC-266 to TC-273), shared so TC-274 and TC-276 replay them.

val MOV: JsonElement = json("""{"state":"moving"}""")
val RED: JsonElement = json("""{"state":"reduced"}""")
val NOP: JsonElement = json("""{"state":"no_permission"}""")

/** `{"state":"still","since":since}`. */
fun stillSince(since: Long): JsonElement = json("""{"state":"still","since":$since}""")

/** The start events of TC-266. */
val START_EVENTS: List<Pair<String, StartIntent?>> = listOf("boot" to BOOT, "restart" to null, "shell" to SHELL)

/** TC-266: the service starts with [intent], optionally at B([level], unplugged); runs to T0+60000. */
fun TrackingHarness.startRun(intent: StartIntent?, level: Int = 72) {
    if (level != 72) batteryAtStart(level)
    start(intent)
    at(60_000)
}

/** TC-267: boot start; `STILL` at T0+300000; at T0+2400000 a fix command; runs to T0+2460000. */
fun TrackingHarness.stillThenFixRun() {
    start(BOOT)
    at(300_000)
    report(Activity.STILL)
    at(360_000)
    at(2_400_000)
    requestFix()
    at(2_460_000)
}

/** TC-268: boot start; no recognition and no reading; runs to T0+690000. */
fun TrackingHarness.noMovementRun() {
    start(BOOT)
    at(690_000)
}

/**
 * TC-269: boot start; `STILL` at T0+300000 with the stop point P0 at T0+301000; at T0+3600000 moving again, by
 * `WALKING` or, when [passive], by a passive reading at P1 (55.6 m from P0); `STILL` again at T0+5400000; runs to
 * T0+5460000.
 */
fun TrackingHarness.backToMovingRun(passive: Boolean) {
    start(BOOT)
    at(300_000)
    report(Activity.STILL)
    at(301_000)
    active(P0)
    at(3_600_000)
    if (passive) passive(P1) else report(Activity.WALKING)
    at(3_660_000)
    // Points 55.6 m apart, less than 10 min apart, keep the no-movement timer (#100) from stopping the run.
    at(3_900_000)
    active(P2)
    at(4_400_000)
    active(P3)
    at(4_900_000)
    active(P4)
    at(5_400_000)
    report(Activity.STILL)
    at(5_460_000)
}

/**
 * TC-270: boot start; B(14, unplugged) at T0+60000; `STILL` at T0+300000 when [still]; B(14, charging) at T0+600000;
 * runs to T0+660000.
 */
fun TrackingHarness.reducedRun(still: Boolean) {
    start(BOOT)
    at(60_000)
    battery(14, false)
    at(120_000)
    at(300_000)
    if (still) report(Activity.STILL)
    at(600_000)
    battery(14, true)
    at(660_000)
}

/** TC-270: boot start; `STILL` at T0+300000; B(14, unplugged) at T0+400000; runs to T0+460000. */
fun TrackingHarness.reducedWhileStillRun() {
    start(BOOT)
    at(300_000)
    report(Activity.STILL)
    at(400_000)
    battery(14, false)
    at(460_000)
}

/** TC-271: boot start at B(10, unplugged); permission revoked at T0+120000, granted at T0+600000; to T0+660000. */
fun TrackingHarness.permissionRun() {
    batteryAtStart(10)
    start(BOOT)
    at(120_000)
    revokeLocation()
    at(180_000)
    at(600_000)
    grantLocation()
    at(660_000)
}

/** TC-272: without location permission, at B(10, unplugged), the service starts with [intent]; runs to T0+60000. */
fun TrackingHarness.withoutPermissionRun(intent: StartIntent?) {
    batteryAtStart(10)
    start(intent)
    at(60_000)
}

/**
 * TC-273: boot start with network; network lost at T0+1000; `STILL` at T0+300000 with the stop point P0 at
 * T0+301000; `WALKING` at T0+900000; network back at T0+1200000 with one `503` then `200`; runs to T0+1800000.
 */
fun TrackingHarness.offlineRun() {
    start(BOOT)
    at(1_000)
    loseNetwork()
    at(300_000)
    report(Activity.STILL)
    at(301_000)
    active(P0)
    at(900_000)
    report(Activity.WALKING)
    // P0 lets P1 re-arm the no-movement timer (#100); points less than 10 min apart keep it from firing.
    at(1_100_000)
    active(P1)
    at(1_200_000)
    responses.answer(status(503))
    networkComesBack()
    at(1_600_000)
    active(P2)
    at(1_800_000)
}
