package com.jorge.locator.tracking

import com.jorge.locator.foreground.BOOT
import com.jorge.locator.foreground.PREV_JSON
import com.jorge.locator.foreground.SHELL
import com.jorge.locator.location.HI_FIX_JSON
import com.jorge.locator.queue.json
import kotlinx.serialization.json.double
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Test

class OneShotTrackingTest : TrackingTestBase() {
    private fun TrackingHarness.requestsWithHi() =
        requests.filter { r -> r.fixes.any { it.getValue("lat").jsonPrimitive.double == 1.234567 } }

    @Test
    fun `TC-154 a one-shot during tracking is sent once with its sample and tracking stays open`() {
        val starts = listOf<Pair<String, TrackingHarness.() -> Unit>>(
            "shell command" to { start(SHELL) },
            "fix command" to { requestFix() },
        )
        val outcomes = starts.map { (name, ask) ->
            run {
                val d = device()
                d.start(BOOT)
                d.report(Activity.WALKING)
                d.at(10_000)
                val moving = mutableListOf(d.tracking.activeRequests.map { it.isMoving() })
                d.ask()
                d.at(12_000)
                moving += d.tracking.activeRequests.map { it.isMoving() }
                d.at(40_000)
                moving += d.tracking.activeRequests.map { it.isMoving() }
                val hi = d.requestsWithHi()
                name to listOf(
                    d.source.highAccuracyRequests,
                    hi.size,
                    hi.singleOrNull()?.samples?.isNotEmpty(),
                    d.cache()?.let { json(it) },
                    moving,
                    d.tracking.opened.size,
                )
            }
        }

        assertEquals(
            listOf("shell command", "fix command").map {
                it to listOf(1, 1, true, json(HI_FIX_JSON), List(3) { listOf(true) }, 1)
            },
            outcomes,
        )
    }

    @Test
    fun `TC-155 a one-shot while still leaves tracking still`() {
        val outcome = run {
            val d = device()
            d.start(BOOT)
            d.at(60_000)
            d.active(P0)
            d.at(100_000)
            d.report(Activity.STILL)
            d.at(103_000)
            d.active(NEAR0)
            d.at(200_000)
            d.start(SHELL)
            d.at(205_000)
            val active = mutableListOf(d.tracking.activeRequests.size)
            d.at(300_000)
            active += d.tracking.activeRequests.size
            d.passive(P3)
            listOf(
                d.source.highAccuracyRequests,
                d.cache()?.let { json(it) },
                active,
                d.serverLats().contains(10.0015),
                d.tracking.activeRequests.map { it.isMoving() },
            )
        }

        assertEquals(listOf(1, json(HI_FIX_JSON), listOf(0, 0), true, listOf(true)), outcome)
    }

    @Test
    fun `TC-156 no tracking point touches the last fix cache`() {
        val outcome = run {
            val d = device()
            d.start(BOOT)
            d.at(60_000)
            d.active(P0)
            d.at(120_000)
            d.active(P1)
            d.at(180_000)
            d.passive(P2)
            d.at(240_000)
            d.report(Activity.STILL)
            d.at(241_000)
            d.active(P3)
            d.at(600_000)
            d.serverFixes().size to d.cache()
        }

        assertEquals(4 to PREV_JSON, outcome)
    }

    @Test
    fun `TC-157 a tracking point during a one-shot is sent and the cache keeps the one-shot fix`() {
        val outcome = run {
            val d = device(permissions = WITH_PERMISSIONS)
            d.start(BOOT)
            d.at(10_000)
            d.start(SHELL)
            d.at(12_000)
            d.active(P1)
            d.at(40_000)
            d.serverLats().contains(10.0005) to d.cache()?.let { json(it) }
        }

        assertEquals(true to json(HI_FIX_JSON), outcome)
    }
}
