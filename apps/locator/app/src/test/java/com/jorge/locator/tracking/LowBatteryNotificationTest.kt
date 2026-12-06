package com.jorge.locator.tracking

import com.jorge.locator.foreground.BOOT
import com.jorge.locator.foreground.BUSY
import com.jorge.locator.foreground.IDLE
import com.jorge.locator.foreground.LocationServiceCore
import com.jorge.locator.foreground.SHELL
import com.jorge.locator.foreground.noPosition
import com.jorge.locator.location.HI_FIX_JSON
import com.jorge.locator.location.T0
import com.jorge.locator.queue.json
import kotlinx.serialization.json.double
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Test

class LowBatteryNotificationTest : TrackingTestBase() {
    private val highKinds = setOf(RequestKind.HIGH)

    private fun TrackingHarness.hiFixes() =
        serverFixes().filter { it.getValue("lat").jsonPrimitive.double == 1.234567 }

    private fun TrackingHarness.stillThenLow() {
        start(BOOT)
        at(60_000)
        report(Activity.STILL)
        at(61_000)
        active(P0)
        at(120_000)
        battery(14, false)
        at(180_000)
    }

    @Test
    fun `TC-235 a fix command in reduced tracking uses high accuracy once and returns to the reduced text`() {
        val outcome = run {
            val d = device()
            d.reducedMoving()
            val openedBefore = d.tracking.opened.size
            d.at(120_000)
            val from = d.surface.shown.size - 1
            val shapes = mutableListOf(d.openShapes())
            d.requestFix()
            shapes += d.openShapes()
            d.at(125_000)
            shapes += d.openShapes()
            listOf(
                d.surface.shown.drop(from).map { it.id to it.text },
                d.source.highAccuracyRequests,
                d.hiFixes().map { it.getValue("prov").jsonPrimitive.content },
                d.cache()?.let { json(it) },
                shapes,
                d.tracking.opened.drop(openedBefore).none { it.kind in highKinds },
            )
        }

        assertEquals(
            listOf(
                listOf(1 to LOW, 1 to BUSY, 1 to LOW),
                1,
                listOf("gps"),
                json(HI_FIX_JSON),
                List(3) { listOf("reduced") },
                true,
            ),
            outcome,
        )
    }

    @Test
    fun `TC-236 a shell command while still in reduced tracking sends HI and returns to the reduced text`() {
        val outcome = run {
            val d = device()
            d.stillThenLow()
            d.at(240_000)
            val before = d.tracking.activeRequests.size
            d.start(SHELL)
            d.at(245_000)
            listOf(before, d.tracking.activeRequests.size, d.hiFixes().size, d.surface.visibleTexts)
        }

        assertEquals(listOf(0, 0, 1, listOf(LOW)), outcome)
    }

    @Test
    fun `TC-236 a failed shell command while still in reduced tracking reports no location and returns to the reduced text`() {
        val outcome = run {
            val d = device(source = noPosition())
            d.stillThenLow()
            d.at(240_000)
            val before = d.tracking.activeRequests.size
            d.start(SHELL)
            d.at(240_000 + 60_000)
            // Only the one-shot's report: the state samples of #86 are all taken before the shell command.
            val noLocation = d.requests.count { r ->
                r.fixes.isEmpty() && r.sampleTs.any { it >= T0 + 240_000 }
            }
            listOf(before, d.tracking.activeRequests.size, noLocation, d.surface.visibleTexts)
        }

        assertEquals(listOf(0, 0, 1, listOf(LOW)), outcome)
    }

    @Test
    fun `TC-237 a battery change during a one-shot keeps the busy text and ends with the new mode's text`() {
        val outcome = run {
            val d = device()
            d.reducedMoving()
            d.at(120_000)
            d.requestFix()
            val during = d.openShapes()
            d.at(122_000)
            d.battery(14, true)
            d.at(124_999)
            val busy = d.surface.visibleTexts
            d.at(125_000)
            listOf(during, busy, d.surface.visibleTexts, d.hiFixes().size, d.openShapes())
        }

        assertEquals(
            listOf(listOf("reduced"), listOf(BUSY), listOf(IDLE), 1, listOf("moving")),
            outcome,
        )
    }

    @Test
    fun `TC-238 a dismissal in reduced tracking shows the reduced notification again`() {
        val outcome = run {
            val d = device()
            d.reducedMoving()
            List(3) {
                d.dismiss()
                d.surface.visible.values.map { Triple(it.id, it.text, it.channel) }
            }
        }

        assertEquals(List(3) { listOf(Triple(1, LOW, LocationServiceCore.CHANNEL)) }, outcome)
    }

    /** Every start event and the fix command, one every 2 min from T0+60000; the state after each. */
    private fun TrackingHarness.everyEvent(): List<Pair<List<String>, List<String>>> {
        val events = listOf<TrackingHarness.() -> Unit>(
            { start(SHELL) },
            { start(BOOT) },
            { dismiss() },
            { requestFix() },
        )
        return events.mapIndexed { i, event ->
            val t = 60_000L + i * 120_000L
            at(t)
            event()
            at(t + 10_000)
            openShapes() to surface.visibleTexts
        }
    }

    @Test
    fun `TC-239 no start event or command switches normal tracking to reduced`() {
        val outcome = run {
            val d = device()
            d.start(BOOT)
            d.everyEvent()
        }

        assertEquals(List(4) { listOf("moving") to listOf(IDLE) }, outcome)
    }

    @Test
    fun `TC-239 no start event or command switches reduced tracking to normal`() {
        val outcome = run {
            val d = device()
            d.reducedMoving()
            d.everyEvent()
        }

        assertEquals(List(4) { listOf("reduced") to listOf(LOW) }, outcome)
    }
}
