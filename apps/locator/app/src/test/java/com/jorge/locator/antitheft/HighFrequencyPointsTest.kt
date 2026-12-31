package com.jorge.locator.antitheft

import com.jorge.locator.foreground.BOOT
import com.jorge.locator.foreground.SHELL
import com.jorge.locator.foreground.StartIntent
import com.jorge.locator.location.HI
import com.jorge.locator.queue.H
import com.jorge.locator.queue.status
import com.jorge.locator.tracking.Activity
import com.jorge.locator.tracking.FAR1
import com.jorge.locator.tracking.NEAR0
import com.jorge.locator.tracking.P0
import com.jorge.locator.tracking.P1
import com.jorge.locator.tracking.TrackingHarness
import com.jorge.locator.tracking.TrackingTestBase
import kotlinx.serialization.json.double
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Test

/** Points of high-frequency tracking (FR-ATTRACK-009 to -012, -016). Times are ms after T0. */
class HighFrequencyPointsTest : TrackingTestBase() {
    /** Boot at T0, then the activation at T0+60000 until T0+1 h. */
    private fun TrackingHarness.inside() {
        start(BOOT)
        at(60_000)
        activate(H)
    }

    @Test
    fun `TC-035 standing still in the same place every 30 s reading is a point and the request stays`() {
        val outcome = run {
            val d = device(antiTheft = true)
            d.inside()
            d.report(Activity.STILL)
            val opened = d.tracking.opened.size
            (1..20).forEach { k ->
                d.at(60_000L + 30_000L * k)
                d.active(P0)
            }
            val ids = d.requests.flatMap { it.fixIds }
            listOf(
                ids.size >= 19 && ids.toSet().size == ids.size,
                d.inHighFrequency(),
                d.tracking.opened.size - opened,
                d.stopOpenedAt(),
            )
        }

        assertEquals(listOf(true, true, 0, emptyList<Long>()), outcome)
    }

    @Test
    fun `TC-036 activity changes and 10 min without moving never touch the high-frequency request`() {
        val outcome = run {
            val d = device(antiTheft = true)
            d.inside()
            val opened = d.tracking.opened.size
            val closed = d.closedCount()
            d.at(90_000)
            d.report(Activity.STILL)
            d.at(120_000)
            d.report(Activity.WALKING)
            d.at(150_000)
            d.report(Activity.IN_VEHICLE)
            d.at(150_000 + 600_000)
            listOf(d.tracking.opened.size - opened, d.closedCount() - closed, d.stopOpenedAt(), d.inHighFrequency())
        }

        assertEquals(listOf(0, 0, emptyList<Long>(), true), outcome)
    }

    @Test
    fun `TC-037 a passive reading is a point only at 50 m or more, a reading of the request always`() {
        val outcome = run {
            val d = device(antiTheft = true)
            d.inside()
            d.at(70_000)
            d.active(P0)
            val opened = d.tracking.opened.size
            d.at(80_000)
            d.passive(NEAR0)
            val afterNear = d.serverFixes().size
            d.at(85_000)
            d.passive(P1)
            val afterFar = d.serverFixes().size
            d.at(100_000)
            d.active(FAR1)
            listOf(
                afterNear,
                afterFar,
                d.serverLats(),
                d.tracking.opened.size - opened,
                d.inHighFrequency(),
            )
        }

        assertEquals(listOf(1, 2, listOf(P0.lat, P1.lat, FAR1.lat), 0, true), outcome)
    }

    @Test
    fun `TC-038 points stored offline are all sent once when the network returns`() {
        val outcome = run {
            val d = device(antiTheft = true)
            d.inside()
            d.loseNetwork()
            (1..5).forEach { k ->
                d.at(60_000L + 30_000L * k)
                d.active(P0)
            }
            d.networkComesBack()
            d.at(400_000)
            val ids = d.requests.flatMap { it.fixIds }
            listOf(ids.size, ids.toSet().size, d.count())
        }

        assertEquals(listOf(5, 5, 0), outcome)
    }

    @Test
    fun `TC-038 a 500 to the batch of offline points is retried without losing or duplicating any`() {
        val outcome = run {
            val d = device(antiTheft = true)
            d.inside()
            d.loseNetwork()
            (1..5).forEach { k ->
                d.at(60_000L + 30_000L * k)
                d.active(P0)
            }
            d.responses.answer(status(500))
            d.networkComesBack()
            d.at(H)
            val sent = d.requests.flatMap { it.fixIds }
            listOf(sent.toSet().size, d.serverTs().toSet().size, d.count())
        }

        assertEquals(listOf(5, 5, 0), outcome)
    }

    @Test
    fun `TC-039 a point is a fix with its own client id and no sample of its own`() {
        val outcome = run {
            val d = device(antiTheft = true)
            d.inside()
            d.at(70_000)
            val samples = d.serverSamples().size
            d.at(90_000)
            d.active(P0)
            d.at(120_000)
            d.active(P0)
            val fixes = d.serverFixes()
            listOf(
                fixes.map { it.containsKey("id") },
                fixes.map { it.getValue("id") }.toSet().size,
                d.serverSamples().size - samples,
                fixes.map { it.getValue("lat").jsonPrimitive.double },
            )
        }

        assertEquals(listOf(listOf(true, true), 2, 0, listOf(P0.lat, P0.lat)), outcome)
    }

    @Test
    fun `TC-040 one-shots from the panel, the screen and the shell keep the mode and the request and add no point`() {
        val outcome = run {
            val d = device(antiTheft = true)
            d.inside()
            val opened = d.tracking.opened.size
            val closed = d.closedCount()
            val during = mutableListOf<Boolean>()
            d.at(100_000)
            d.requestFix()
            during += d.inHighFrequency()
            d.at(110_000)
            d.start(StartIntent())
            during += d.inHighFrequency()
            d.at(120_000)
            d.start(SHELL)
            during += d.inHighFrequency()
            d.at(200_000)
            listOf(
                during,
                d.inHighFrequency(),
                d.tracking.opened.size - opened,
                d.closedCount() - closed,
                d.serverLats().count { it == HI.lat },
            )
        }

        assertEquals(listOf(listOf(true, true, true), true, 0, 0, 3), outcome)
    }
}
