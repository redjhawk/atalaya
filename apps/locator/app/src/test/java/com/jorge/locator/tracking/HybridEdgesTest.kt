package com.jorge.locator.tracking

import com.jorge.locator.FakeTrackingLocation
import com.jorge.locator.TrackingEvent
import com.jorge.locator.foreground.BOOT
import kotlinx.coroutines.test.TestScope
import org.junit.Assert.assertEquals
import org.junit.Test

class HybridEdgesTest : TrackingTestBase() {
    @Test
    fun `TC-201 passive readings are stored but neither raise nor lower`() {
        val outcome = run {
            val d = device()
            d.start(BOOT)
            d.activeAt(60_000, P0, 40.0)
            d.at(120_000)
            d.passive(P1, acc = 400.0)
            val afterBadPassive = d.openKinds()
            d.activeAt(180_000, P2, 150.0)
            listOf(P3 to 200_000L, P4 to 220_000L, P5 to 240_000L).forEach { (p, ms) ->
                d.at(ms)
                d.passive(p, acc = 5.0)
            }
            listOf(afterBadPassive, d.openKinds(), d.serverLats())
        }

        assertEquals(
            listOf(
                listOf(RequestKind.BALANCED),
                listOf(RequestKind.HIGH),
                listOf(10.0, 10.0005, 10.001, 10.0015, 10.002, 10.0025),
            ),
            outcome,
        )
    }

    @Test
    fun `TC-202 without Play services a bad network reading opens a gps request until three good readings`() {
        val outcome = run {
            val d = device(playServices = false)
            d.start(BOOT)
            val network = d.tracking.activeRequests.single()
            d.activeAt(60_000, P0, 150.0, prov = "network")
            val afterBad = d.tracking.activeRequests.toList()
            d.at(3_660_000)
            val anHourLater = d.tracking.activeRequests.toList()
            listOf(P1 to 10.0, P2 to 12.0, P3 to 9.0).forEachIndexed { i, (p, acc) ->
                d.activeAt(3_780_000L + i * 120_000L, p, acc, prov = "gps")
            }
            val gps = network.copy(kind = RequestKind.GPS)
            listOf(afterBad == listOf(gps), anHourLater == listOf(gps), d.tracking.activeRequests == listOf(network))
        }

        assertEquals(listOf(true, true, true), outcome)
    }

    @Test
    fun `TC-203 the high request stays open while it gives no readings`() {
        val outcome = run {
            val d = device()
            d.goHigh()
            (120_000L..719_999L step 59_999L).map {
                d.at(it)
                d.tracking.activeRequests.map { r -> r.isHigh() }
            }.distinct()
        }

        assertEquals(listOf(listOf(true)), outcome)
    }

    @Test
    fun `TC-204 never two active requests and high only after a bad moving reading while moving`() {
        val violations = scenarios.map { (name, scenario) ->
            run {
                val d = scenario()
                val wentHigh = d.tracking.opened.any { it.kind == RequestKind.HIGH || it.kind == RequestKind.GPS }
                name to (wentHigh to violations(d.tracking))
            }
        }

        assertEquals(scenarios.map { it.first to (true to emptyList<String>()) }, violations)
    }

    /** The runs of TC-189, TC-192, TC-193, TC-195, TC-196, TC-197, TC-199 and TC-202. */
    private val scenarios: List<Pair<String, TestScope.() -> TrackingHarness>> = listOf(
        "TC-189" to {
            device().apply {
                start(BOOT)
                activeAt(60_000, P0, 40.0)
                activeAt(120_000, P1, 150.0)
                activeAt(240_000, P2, 8.0)
            }
        },
        "TC-192" to {
            device().apply {
                goHigh()
                activeAt(240_000, P2, 10.0)
                activeAt(360_000, P3, 12.0)
                activeAt(480_000, P4, 9.0)
            }
        },
        "TC-193" to {
            device().apply {
                goHigh()
                listOf(P2 to 10.0, P3 to 80.0, P4 to 12.0, P5 to 9.0, P6 to 11.0)
                    .forEachIndexed { i, (p, acc) -> activeAt(240_000L + i * 120_000L, p, acc) }
            }
        },
        "TC-195" to {
            device().apply {
                start(BOOT)
                listOf(P0 to 10.0, P1 to 12.0, P2 to 150.0, P3 to 9.0, P4 to 11.0, P5 to 8.0, P6 to 200.0)
                    .forEachIndexed { i, (p, acc) -> activeAt(60_000L + i * 120_000L, p, acc) }
            }
        },
        "TC-196" to {
            device().apply {
                goHigh()
                at(180_000)
                report(Activity.STILL)
                activeAt(181_000, P2, 20.0)
                at(900_000)
                report(Activity.WALKING)
            }
        },
        "TC-197" to {
            device().apply {
                goHigh()
                at(720_000)
                activeAt(721_000, P2, 30.0)
                at(1_000_000)
                passive(P3, acc = 20.0)
            }
        },
        "TC-199" to {
            device().apply {
                goHigh()
                at(180_000)
                report(Activity.STILL)
                activeAt(181_000, P2, 300.0)
                at(900_000)
            }
        },
        "TC-202" to {
            device(playServices = false).apply {
                start(BOOT)
                activeAt(60_000, P0, 150.0, prov = "network")
                at(3_660_000)
                listOf(P1 to 10.0, P2 to 12.0, P3 to 9.0)
                    .forEachIndexed { i, (p, acc) -> activeAt(3_780_000L + i * 120_000L, p, acc, prov = "gps") }
            }
        },
    )

    /** Breaks of the FR-HYBRID-007 and FR-HYBRID-008 invariants in the provider's record. */
    private fun violations(tracking: FakeTrackingLocation): List<String> {
        val found = mutableListOf<String>()
        if (tracking.maxActiveOpen > 1) found += "${tracking.maxActiveOpen} active requests open at once"
        val highKinds = setOf(RequestKind.HIGH, RequestKind.GPS)
        val baseKinds = setOf(RequestKind.BALANCED, RequestKind.NETWORK)
        // The event that caused an opening: the last one before it that is not a closing.
        var cause: TrackingEvent? = null
        var still = false
        tracking.events.forEachIndexed { i, event ->
            if (event is TrackingEvent.Opened) {
                val request = event.request
                if (request.minDistanceM == 0.0) still = true
                if (request.kind in baseKinds && request.minDistanceM == 50.0) still = false
                if (request.kind in highKinds) {
                    val reading = cause as? TrackingEvent.Delivered
                    val byMoving = reading?.request?.let { it.kind in baseKinds && it.minDistanceM == 50.0 } == true
                    if (!byMoving || reading!!.reading.acc <= 100.0) {
                        found += "high opened at event $i without a bad moving reading"
                    }
                    if (still) found += "high opened at event $i while still"
                }
            }
            if (event !is TrackingEvent.Closed) cause = event
        }
        return found
    }
}
