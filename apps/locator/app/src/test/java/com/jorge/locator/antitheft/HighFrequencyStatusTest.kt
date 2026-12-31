package com.jorge.locator.antitheft

import com.jorge.locator.foreground.BOOT
import com.jorge.locator.location.T0
import com.jorge.locator.queue.H
import com.jorge.locator.queue.json
import com.jorge.locator.tracking.Activity
import com.jorge.locator.tracking.TrackingTestBase
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import org.junit.Assert.assertEquals
import org.junit.Test

/** The tracking state `anti_theft` in the samples (FR-ATTRACK-030, FR-TRKSTATUS-024). Times are ms after T0. */
class HighFrequencyStatusTest : TrackingTestBase() {
    @Test
    fun `TC-060 entering sends an anti_theft sample without since within 1 min, leaving a moving one`() {
        val outcome = run {
            val d = device(antiTheft = true)
            d.start(BOOT)
            d.at(60_000)
            val before = d.serverSamples().size
            d.activate(H)
            d.at(120_000)
            val entered = d.serverSamples().drop(before)
            d.at(180_000)
            val beforeExit = d.serverSamples().size
            d.deactivate()
            d.at(240_000)
            val left = d.serverSamples().drop(beforeExit)
            listOf(
                entered.map { d.trackingOf(it) },
                entered.map { it.getValue("ts").jsonPrimitive.long - T0 <= 120_000 },
                entered.map { it.containsKey("id") },
                left.map { d.trackingOf(it) },
                d.count(),
            )
        }

        assertEquals(
            listOf(
                listOf(json("""{"state":"anti_theft"}""")),
                listOf(true),
                listOf(true),
                listOf(json("""{"state":"moving"}""")),
                0,
            ),
            outcome,
        )
    }

    @Test
    fun `TC-061 the battery under 5 % shows reduced and plugging in shows anti_theft again, once each`() {
        val states = run {
            val d = device(antiTheft = true)
            d.start(BOOT)
            d.at(60_000)
            val before = d.serverSamples().size
            d.activate(H)
            d.at(90_000)
            d.battery(4, false)
            d.at(100_000)
            d.battery(3, false)
            d.at(120_000)
            d.battery(3, true)
            d.at(130_000)
            d.battery(90, true)
            d.at(200_000)
            d.serverStates().drop(before)
        }

        assertEquals(listOf("anti_theft", "reduced", "anti_theft"), states)
    }

    @Test
    fun `TC-062 no_permission wins over anti_theft, anti_theft over reduced`() {
        val states = run {
            val d = device(antiTheft = true)
            d.batteryAtStart(12)
            d.start(BOOT)
            d.at(60_000)
            val before = d.serverSamples().size
            d.activate(H)
            d.at(90_000)
            d.revokeLocation()
            d.at(150_000)
            d.grantLocation()
            d.at(210_000)
            d.serverStates().drop(before)
        }

        assertEquals(listOf("anti_theft", "no_permission", "anti_theft"), states)
    }

    @Test
    fun `TC-064 standing still for 10 min in high frequency produces no still sample`() {
        val states = run {
            val d = device(antiTheft = true)
            d.start(BOOT)
            d.at(60_000)
            val before = d.serverSamples().size
            d.activate(H)
            d.at(70_000)
            d.report(Activity.STILL)
            d.at(70_000 + 600_000)
            d.serverStates().drop(before)
        }

        assertEquals(listOf("anti_theft"), states)
    }
}
