package com.jorge.locator.tracking

import com.jorge.locator.foreground.BOOT
import org.junit.Assert.assertEquals
import org.junit.Test

class ResumeTest : TrackingTestBase() {
    /** TC-179 for one reported activity: what it observed, and the requests the provider recorded. */
    private fun resumeAfterTimeout(activity: Activity): Pair<List<Any>, List<ActiveRequest>> = run {
        val d = device()
        d.start(BOOT)
        d.at(630_000)
        val stillCount = d.tracking.activeRequests.size
        d.at(1_200_000)
        d.report(activity)
        val afterReport = d.tracking.activeRequests.map { it.isMoving() }
        d.at(1_260_000)
        d.active(P1)
        d.at(1_799_999)
        val beforeLimit = d.tracking.activeRequests.map { it.isMoving() }
        d.at(1_830_000)
        listOf(stillCount, afterReport, d.serverLats(), beforeLimit, d.tracking.activeRequests.size) to
            d.tracking.opened.toList()
    }

    /** TC-181 for one way of going still: what it observed, and the requests the provider recorded. */
    private fun passiveResume(byTimeout: Boolean): Pair<List<Any>, List<ActiveRequest>> = run {
        val d = device()
        d.start(BOOT)
        d.at(60_000)
        d.active(P0)
        if (byTimeout) {
            d.at(630_000)
        } else {
            d.at(120_000)
            d.report(Activity.STILL)
            d.at(150_000)
        }
        val stillCount = d.tracking.activeRequests.size
        d.at(700_000)
        d.passive(NEAR0)
        val afterNear = d.tracking.activeRequests.size to d.serverLats()
        d.at(800_000)
        d.passive(P1)
        val afterP1 = d.tracking.activeRequests.map { it.isMoving() }
        d.at(860_000)
        d.active(P2)
        listOf(stillCount, afterNear, afterP1, d.serverLats(), d.serverProvs(), d.serverTs()) to
            d.tracking.opened.toList()
    }

    private val resumeActivities = listOf(Activity.UNKNOWN, Activity.WALKING, Activity.IN_VEHICLE)

    @Test
    fun `TC-179 leaving STILL or any movement resumes moving after still by timeout and restarts the count`() {
        val outcomes = resumeActivities.map { it to resumeAfterTimeout(it).first }

        val expected = listOf(0, listOf(true), listOf(10.0005), listOf(true), 0)
        assertEquals(resumeActivities.map { it to expected }, outcomes)
    }

    @Test
    fun `TC-181 a passive reading at 50 m or more resumes moving from either kind of still and is stored`() {
        val outcomes = listOf(true, false).map { passiveResume(it).first }

        val expected = listOf(
            0,
            0 to listOf(10.0),
            listOf(true),
            listOf(10.0, 10.0005, 10.001),
            listOf("fused", "gps", "fused"),
            listOf(1_000_000_060_000L, 1_000_000_800_000L, 1_000_000_860_000L),
        )
        assertEquals(listOf(expected, expected), outcomes)
    }

    @Test
    fun `TC-185 every request recorded through resume by activity or by passive reading is high accuracy`() {
        val recorded = resumeActivities.flatMap { resumeAfterTimeout(it).second } +
            listOf(true, false).flatMap { passiveResume(it).second }

        assertEquals(listOf(RequestKind.HIGH), recorded.map { it.kind }.distinct())
    }

    @Test
    fun `TC-182 a passive reading at 50 m or more while moving opens no second request`() {
        val outcome = run {
            val d = device()
            d.start(BOOT)
            d.report(Activity.WALKING)
            d.at(60_000)
            d.active(P0)
            d.at(120_000)
            val before = d.tracking.activeRequests.map { it.isMoving() }
            d.passive(P1)
            val after = d.tracking.activeRequests.map { it.isMoving() }
            listOf(before, after, d.serverLats())
        }

        assertEquals(listOf(listOf(true), listOf(true), listOf(10.0, 10.0005)), outcome)
    }
}
