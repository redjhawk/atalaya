package com.jorge.locator.service

import com.jorge.locator.tracking.ActiveRequest
import com.jorge.locator.tracking.RequestKind
import org.junit.Assert.assertEquals
import org.junit.Test

class FusedRequestMappingTest {
    private val moving = ActiveRequest(RequestKind.BALANCED, 300_000L, 50.0)

    /** The moving and stop requests the tracking provider records in TC-174. */
    private val recorded = listOf(
        ActiveRequest(RequestKind.BALANCED, 120_000L, 50.0),
        ActiveRequest(RequestKind.BALANCED, 1_000L, 0.0),
    )

    @Test
    fun `TC-184 no tracking request waits for an accurate location and all are balanced power`() {
        val built = (listOf(moving) + recorded).map { it.toFusedRequest() }

        val flags = built.map { it.isWaitForAccurateLocation to it.priority }
        assertEquals(List(3) { false to 102 }, flags)
    }

    @Test
    fun `TC-184 the moving request keeps its interval and minimum update distance`() {
        val built = moving.toFusedRequest()

        assertEquals(300_000L to 50.0f, built.intervalMillis to built.minUpdateDistanceMeters)
    }

    @Test
    fun `TC-205 the high request maps to high accuracy with the moving interval and distance`() {
        val built = ActiveRequest(RequestKind.HIGH, 120_000L, 50.0).toFusedRequest()

        assertEquals(
            listOf(100, 120_000L, 50.0f, false),
            listOf(built.priority, built.intervalMillis, built.minUpdateDistanceMeters, built.isWaitForAccurateLocation),
        )
    }

    @Test
    fun `TC-215 the reduced request maps to balanced power every 15 min at the fastest without waiting`() {
        val built = ActiveRequest(RequestKind.BALANCED, 900_000L, 50.0, 900_000L).toFusedRequest()

        assertEquals(
            listOf(102, 900_000L, 900_000L, 50.0f, false),
            listOf(
                built.priority,
                built.intervalMillis,
                built.minUpdateIntervalMillis,
                built.minUpdateDistanceMeters,
                built.isWaitForAccurateLocation,
            ),
        )
    }

    @Test
    fun `TC-018 the high accuracy moving request maps to priority 100, 5 min, 50 m, without waiting`() {
        val built = ActiveRequest(RequestKind.HIGH, 300_000L, 50.0).toFusedRequest()

        assertEquals(
            listOf(100, 300_000L, 50.0f, false),
            listOf(built.priority, built.intervalMillis, built.minUpdateDistanceMeters, built.isWaitForAccurateLocation),
        )
    }

    @Test
    fun `TC-018 the reduced request maps to priority 102 every 15 min`() {
        val built = ActiveRequest(RequestKind.BALANCED, 900_000L, 50.0, 900_000L).toFusedRequest()

        assertEquals(102 to 900_000L, built.priority to built.intervalMillis)
    }

    @Test
    fun `TC-018 the stop point maps to high accuracy in normal tracking and balanced in reduced tracking`() {
        val normal = ActiveRequest(RequestKind.HIGH, 1_000L, 0.0).toFusedRequest()
        val reduced = ActiveRequest(RequestKind.BALANCED, 1_000L, 0.0).toFusedRequest()

        assertEquals(
            listOf(100 to false, 102 to false),
            listOf(normal, reduced).map { it.priority to it.isWaitForAccurateLocation },
        )
    }

    @Test
    fun `TC-205 the balanced moving request keeps balanced power`() {
        val built = ActiveRequest(RequestKind.BALANCED, 120_000L, 50.0).toFusedRequest()

        assertEquals(102 to false, built.priority to built.isWaitForAccurateLocation)
    }
}
