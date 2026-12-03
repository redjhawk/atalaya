package com.jorge.locator.tracking

import com.jorge.locator.foreground.BOOT
import com.jorge.locator.location.Reading
import com.jorge.locator.location.T0
import com.jorge.locator.queue.CLIENT_ID_RULE
import com.jorge.locator.queue.json
import com.jorge.locator.queue.status
import com.jorge.locator.queue.withoutId
import org.junit.Assert.assertEquals
import org.junit.Test

class MovingTest : TrackingTestBase() {
    @Test
    fun `TC-133 a moving reading reaches the server at once as a fix with its reading time and no sample`() {
        val outcome = run {
            val d = device(permissions = WITH_PERMISSIONS)
            d.start(BOOT)
            d.at(60_000)
            d.active(P0, readAt = 59_000)
            // The start sample of #86 travels alone: count only the requests that carry a fix.
            val request = d.fixRequests.singleOrNull()
            listOf(
                d.fixRequests.size,
                request?.fixes?.map { it.withoutId() },
                request?.fixIds?.all { CLIENT_ID_RULE.matches(it) },
                request?.samples,
                d.count(),
            )
        }

        assertEquals(
            listOf(
                1,
                listOf(json("""{"lat":10.0,"lon":20.0,"acc":25.0,"ts":1000000059000,"prov":"fused"}""")),
                true,
                emptyList<Any>(),
                0,
            ),
            outcome,
        )
    }

    @Test
    fun `TC-134 a 20 minute walk gives five points each sent when taken`() {
        val outcome = run {
            val d = device()
            d.start(BOOT)
            d.report(Activity.WALKING)
            listOf(P1, P2, P3, P4, P5).forEachIndexed { i, p ->
                d.at(240_000L * (i + 1))
                d.active(p)
            }
            d.at(1_200_000)
            listOf(
                d.serverTs(),
                d.serverLats(),
                d.requests.flatMap { r -> r.fixTs.map { r.atMs - it } },
                d.requests.flatMap { it.fixIds }.toSet().size,
            )
        }

        assertEquals(
            listOf(
                listOf(1_000_000_240_000L, 1_000_000_480_000L, 1_000_000_720_000L, 1_000_000_960_000L, 1_000_001_200_000L),
                listOf(10.0005, 10.001, 10.0015, 10.002, 10.0025),
                List(5) { 0L },
                5,
            ),
            outcome,
        )
    }

    @Test
    fun `TC-135 a moving reading under 50 m from the last point is not sent`() {
        val outcome = run {
            val d = device(permissions = WITH_PERMISSIONS)
            d.start(BOOT)
            d.at(60_000)
            d.active(P0)
            d.at(120_000)
            d.active(NEAR0)
            d.at(180_000)
            d.active(P1)
            d.serverLats() to d.count()
        }

        assertEquals(listOf(10.0, 10.0005) to 0, outcome)
    }

    @Test
    fun `TC-136 invalid moving readings are never sent and every real provider is`() {
        val p0 = Reading(lat = 10.0, lon = 20.0, acc = 25.0, prov = "fused", timeMs = T0 + 60_000L)
        val invalid = listOf(
            p0.copy(prov = "passive"),
            p0.copy(prov = ""),
            p0.copy(lat = 91.0),
            p0.copy(lon = 181.0),
            p0.copy(acc = -1.0),
            p0.copy(lat = Double.NaN),
        )
        val invalidOutcomes = invalid.map { reading ->
            run {
                val d = device(permissions = WITH_PERMISSIONS)
                d.start(BOOT)
                d.at(60_000)
                d.active(reading)
                d.serverFixes().size to d.count()
            }
        }
        val valid = run {
            val d = device(permissions = WITH_PERMISSIONS)
            d.start(BOOT)
            d.at(60_000)
            d.active(P0, prov = "gps")
            d.at(120_000)
            d.active(P1, prov = "fused")
            d.at(180_000)
            d.active(P2, prov = "network")
            d.serverProvs()
        }

        assertEquals(
            List(6) { 0 to 0 } to listOf("gps", "fused", "network"),
            invalidOutcomes to valid,
        )
    }

    @Test
    fun `TC-137 an unconfirmed point is retried with the same client id`() {
        val outcome = run {
            val d = device(permissions = WITH_PERMISSIONS)
            // The boot start sample (#86) is confirmed first; the 503 then falls on the request carrying P0.
            d.start(BOOT)
            d.at(30_000)
            d.responses.answer(status(503))
            d.at(60_000)
            d.active(P0)
            d.at(600_000)
            val withP0 = d.requests.filter { r -> r.fixes.any { it.getValue("lat").toString() == "10.0" } }
            listOf(withP0.size >= 2, withP0.flatMap { it.fixIds }.toSet().size, d.count())
        }

        assertEquals(listOf(true, 1, 0), outcome)
    }

    @Test
    fun `TC-138 a rejected point is dropped`() {
        val outcome = run {
            val d = device(permissions = WITH_PERMISSIONS)
            d.responses.otherwise = status(400)
            d.start(BOOT)
            d.at(60_000)
            d.active(P0)
            d.at(600_000)
            d.fixRequests.size to d.count()
        }

        assertEquals(1 to 0, outcome)
    }
}
