package com.jorge.locator.tracking

import com.jorge.locator.location.T0
import kotlinx.serialization.json.double
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class TrackingStatusChangeTest : TrackingTestBase() {
    /** The `tracking` of every sample received up to T0+[ms]. */
    private fun TrackingHarness.trackingsBy(ms: Long) =
        requests.filter { it.atMs <= T0 + ms }.flatMap { it.samples }.map { trackingOf(it) }

    @Test
    fun `TC-267 going still sends a still sample with the stop time`() {
        val outcome = run {
            val d = device()
            d.stillThenFixRun()
            d.trackingsBy(360_000)
        }

        assertEquals(listOf(MOV, stillSince(1_000_000_300_000L)), outcome)
    }

    @Test
    fun `TC-267 the fix command report carries the same still state and nothing else is sent`() {
        val outcome = run {
            val d = device()
            d.stillThenFixRun()
            d.requests.map { r ->
                r.fixes.any { it.getValue("lat").jsonPrimitive.double == 1.234567 } to r.samples.map { d.trackingOf(it) }
            }.filter { (_, samples) -> samples.isNotEmpty() }
        }

        assertEquals(
            listOf(
                false to listOf(MOV),
                false to listOf(stillSince(1_000_000_300_000L)),
                true to listOf(stillSince(1_000_000_300_000L)),
            ),
            outcome,
        )
    }

    @Test
    fun `TC-268 a stop by lack of movement sends one still sample with the stop request time`() {
        val outcome = run {
            val d = device()
            d.noMovementRun()
            val stillRequests = d.requests.flatMap { r ->
                r.samples.map { d.trackingOf(it) }
                    .filter { it?.jsonObject?.get("state")?.jsonPrimitive?.content == "still" }
                    .map { r.atMs to it!!.jsonObject.getValue("since").jsonPrimitive.long }
            }
            stillRequests to d.stopOpenedAt().firstOrNull()
        }
        val (stills, openedAt) = outcome
        val (arrivedAt, since) = stills.singleOrNull() ?: (0L to 0L)

        assertTrue(
            "still samples $stills, stop request opened at $openedAt",
            stills.size == 1 &&
                openedAt != null &&
                since == T0 + openedAt &&
                since in 1_000_000_000_000L..1_000_000_630_000L &&
                arrivedAt - since in 0L..60_000L,
        )
    }

    @Test
    fun `TC-269 moving again by recognition sends moving and a new stop gets a new time`() {
        val outcome = run {
            val d = device()
            d.backToMovingRun(passive = false)
            listOf(d.trackingsBy(3_660_000), d.trackingsBy(5_460_000))
        }

        assertEquals(
            listOf(
                listOf(MOV, stillSince(1_000_000_300_000L), MOV),
                listOf(MOV, stillSince(1_000_000_300_000L), MOV, stillSince(1_000_005_400_000L)),
            ),
            outcome,
        )
    }

    @Test
    fun `TC-269 moving again by a passive reading sends moving`() {
        val outcome = run {
            val d = device()
            d.backToMovingRun(passive = true)
            d.trackingsBy(3_660_000)
        }

        assertEquals(listOf(MOV, stillSince(1_000_000_300_000L), MOV), outcome)
    }

    @Test
    fun `TC-270 reduced beats still and leaving reduced reports the stop`() {
        val outcome = run {
            val d = device()
            d.reducedRun(still = true)
            listOf(d.trackingsBy(120_000), d.trackingsBy(599_999), d.serverTrackings())
        }

        assertEquals(
            listOf(
                listOf(MOV, RED),
                listOf(MOV, RED),
                listOf(MOV, RED, stillSince(1_000_000_300_000L)),
            ),
            outcome,
        )
    }

    @Test
    fun `TC-270 leaving reduced without a stop reports moving`() {
        val outcome = run {
            val d = device()
            d.reducedRun(still = false)
            d.serverTrackings()
        }

        assertEquals(listOf(MOV, RED, MOV), outcome)
    }

    @Test
    fun `TC-270 entering reduced while still reports reduced`() {
        val outcome = run {
            val d = device()
            d.reducedWhileStillRun()
            d.serverTrackings()
        }

        assertEquals(listOf(MOV, stillSince(1_000_000_300_000L), RED), outcome)
    }

    @Test
    fun `TC-271 a revoked permission beats reduced and its return reports reduced`() {
        val outcome = run {
            val d = device()
            d.permissionRun()
            listOf(d.trackingsBy(180_000), d.trackingsBy(660_000))
        }

        assertEquals(listOf(listOf(RED, NOP), listOf(RED, NOP, RED)), outcome)
    }
}
