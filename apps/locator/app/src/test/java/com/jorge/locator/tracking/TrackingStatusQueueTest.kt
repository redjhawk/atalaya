package com.jorge.locator.tracking

import com.jorge.locator.location.T0
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Test

class TrackingStatusQueueTest : TrackingTestBase() {
    @Test
    fun `TC-273 state samples taken offline are sent when the network returns`() {
        val outcome = run {
            val d = device()
            d.offlineRun()
            val start = d.requests.first().sampleIds
            val later = d.requests.drop(1).flatMap { it.samples }
                .associate { it.getValue("id").jsonPrimitive.content to d.trackingOf(it) }
            listOf(
                d.requests.count { it.atMs < T0 + 1_200_000 },
                later.values.toList(),
                later.keys.size == 2 && later.keys.none { it in start },
                d.count(),
            )
        }

        assertEquals(listOf(1, listOf(stillSince(1_000_000_300_000L), MOV), true, 0), outcome)
    }

    @Test
    fun `TC-273 across the 503 retry each state sample is confirmed exactly once`() {
        val outcome = run {
            val d = device()
            d.offlineRun()
            // Request 0 is the start sample (200), request 1 the first after the network returned (503).
            val confirmed = d.requests.drop(2).flatMap { it.sampleIds }
            val sent = d.requests.drop(1).flatMap { it.sampleIds }.toSet()
            sent.map { id -> confirmed.count { it == id } }
        }

        assertEquals(listOf(1, 1), outcome)
    }
}
