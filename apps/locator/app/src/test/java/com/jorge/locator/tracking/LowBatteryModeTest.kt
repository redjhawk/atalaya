package com.jorge.locator.tracking

import com.jorge.locator.TrackingEvent
import com.jorge.locator.foreground.BOOT
import com.jorge.locator.foreground.IDLE
import com.jorge.locator.foreground.LocationServiceCore
import com.jorge.locator.service.toFusedRequest
import org.junit.Assert.assertEquals
import org.junit.Test

class LowBatteryModeTest : TrackingTestBase() {
    @Test
    fun `TC-213 low battery while moving replaces the moving request by the reduced one without a reading`() {
        val outcome = run {
            val d = device()
            d.start(BOOT)
            d.at(30_000)
            d.active(P0)
            val before = d.tracking.activeRequests.map { it.isMoving() }
            val moving = d.tracking.activeRequests.single()
            d.at(60_000)
            d.battery(14, false)
            d.at(120_000)
            listOf(
                before,
                d.tracking.events.contains(TrackingEvent.Closed(moving)),
                d.openShapes(),
                d.tracking.activeRequests.map { it.toFusedRequest().isWaitForAccurateLocation },
                d.surface.visible.values.map { Triple(it.id, it.text, it.channel) },
                d.surface.ids,
                d.tracking.maxActiveOpen,
                d.surface.inconsistentStates,
            )
        }

        assertEquals(
            listOf(
                listOf(true),
                true,
                listOf("reduced"),
                listOf(false),
                listOf(Triple(1, LOW, LocationServiceCore.CHANNEL)),
                setOf(1),
                1,
                0,
            ),
            outcome,
        )
    }

    @Test
    fun `TC-214 without Google Play services reduced tracking uses the network provider and never GPS`() {
        val outcome = run {
            val d = device(permissions = WITH_PERMISSIONS, playServices = false)
            d.start(BOOT)
            d.at(60_000)
            d.battery(14, false)
            d.at(120_000)
            val reduced = d.tracking.activeRequests.map { it.isReduced(RequestKind.NETWORK) }
            d.activeAt(960_000, P0, 150.0, prov = "network")
            d.activeAt(1_860_000, P1, 300.0, prov = "network")
            listOf(
                reduced,
                d.tracking.activeRequests.map { it.isReduced(RequestKind.NETWORK) },
                d.tracking.opened.all { it.kind == RequestKind.NETWORK },
                d.serverLats(),
                d.serverAccs(),
            )
        }

        assertEquals(
            listOf(listOf(true), listOf(true), true, listOf(10.0, 10.0005), listOf(150.0, 300.0)),
            outcome,
        )
    }

    @Test
    fun `TC-216 only below 15 percent and not charging enters reduced tracking`() {
        val batteries = listOf(15 to false, 14 to true, 0 to true, 14 to false, 0 to false)
        val outcomes = batteries.map { (level, charging) ->
            run {
                val d = device()
                d.start(BOOT)
                d.at(60_000)
                d.battery(level, charging)
                d.at(180_000)
                (level to charging) to (d.openShapes() to d.surface.visibleTexts)
            }
        }

        assertEquals(
            listOf(
                (15 to false) to (listOf("moving") to listOf(IDLE)),
                (14 to true) to (listOf("moving") to listOf(IDLE)),
                (0 to true) to (listOf("moving") to listOf(IDLE)),
                (14 to false) to (listOf("reduced") to listOf(LOW)),
                (0 to false) to (listOf("reduced") to listOf(LOW)),
            ),
            outcomes,
        )
    }

    @Test
    fun `TC-217 the mode keeps between 15 and 19 percent and leaves at 20`() {
        val levels = listOf(14, 13, 13, 17, 19, 20, 19, 17, 15, 14)
        val outcome = run {
            val d = device()
            d.start(BOOT)
            // A far active reading every 5 min keeps the device moving; never at the instant of a report or timeout.
            val readings = (0 until 20).map { k -> 30_000L + k * 300_000L to Pos(10.0 + 0.0005 * k, 20.0) }
            val reports = levels.mapIndexed { i, level -> 60_000L + i * 600_000L to level }
            val seen = mutableListOf<Pair<Int, Pair<List<String>, List<String>>>>()
            val events = readings.map { (t, p) -> t to { d.active(p) } } +
                reports.map { (t, level) ->
                    t to {
                        d.battery(level, false)
                        seen += level to (d.openShapes() to d.surface.visibleTexts)
                    }
                }
            events.sortedBy { it.first }.forEach { (t, act) ->
                d.at(t)
                act()
            }
            Triple(seen, d.tracking.maxActiveOpen, d.surface.inconsistentStates)
        }

        val reduced = listOf("reduced") to listOf(LOW)
        val normal = listOf("moving") to listOf(IDLE)
        assertEquals(
            Triple(
                levels.zip(
                    listOf(reduced, reduced, reduced, reduced, reduced, normal, normal, normal, normal, reduced),
                ),
                1,
                0,
            ),
            outcome,
        )
    }

    @Test
    fun `TC-218 plugging in returns to the balanced moving request and unplugging at 14 percent reduces again`() {
        val outcome = run {
            val d = device()
            d.reducedMoving()
            val reducedFrom = d.tracking.opened.size
            d.at(120_000)
            val reducedOpened = d.tracking.opened.drop(reducedFrom)
            d.battery(14, true)
            d.at(180_000)
            val plugged = listOf(d.openShapes(), d.surface.visibleTexts)
            d.at(300_000)
            val unpluggedFrom = d.tracking.opened.size
            d.battery(14, false)
            d.at(360_000)
            val unpluggedOpened = d.tracking.opened.drop(unpluggedFrom)
            listOf(
                plugged,
                listOf(d.openShapes(), d.surface.visibleTexts),
                (reducedOpened + unpluggedOpened).none { it.kind == RequestKind.HIGH },
                d.surface.ids,
                d.surface.visible.values.map { it.channel },
            )
        }

        assertEquals(
            listOf(
                listOf(listOf("moving"), listOf(IDLE)),
                listOf(listOf("reduced"), listOf(LOW)),
                true,
                setOf(1),
                listOf(LocationServiceCore.CHANNEL),
            ),
            outcome,
        )
    }

    @Test
    fun `TC-219 reaching 20 percent or charging leaves reduced tracking`() {
        val batteries = listOf(20 to false, 100 to true, 19 to true)
        val outcomes = batteries.map { (level, charging) ->
            run {
                val d = device()
                d.reducedMoving()
                val before = d.openShapes()
                d.at(120_000)
                d.battery(level, charging)
                d.at(180_000)
                (level to charging) to listOf(before, d.openShapes(), d.surface.visibleTexts)
            }
        }

        assertEquals(
            batteries.map { it to listOf(listOf("reduced"), listOf("moving"), listOf(IDLE)) },
            outcomes,
        )
    }

    @Test
    fun `TC-222 a battery that becomes unreadable returns to normal tracking and the service keeps running`() {
        val outcome = run {
            val d = device()
            d.reducedMoving()
            val reduced = d.openShapes()
            d.at(120_000)
            d.unreadableBattery()
            d.at(180_000)
            listOf(reduced, d.openShapes(), d.surface.visibleTexts, d.surface.running)
        }

        assertEquals(listOf(listOf("reduced"), listOf("moving"), listOf(IDLE), true), outcome)
    }
}
