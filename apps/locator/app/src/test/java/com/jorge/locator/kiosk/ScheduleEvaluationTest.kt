package com.jorge.locator.kiosk

import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.time.Instant

class ScheduleEvaluationTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private fun utc(instant: String): Long = Instant.parse(instant).toEpochMilli()

    @Test
    fun `TC-003 overlapping slots keep the kiosk until the last one ends`() {
        val set = listOf(S("mon", "22:00", "07:00"), S("tue", "06:00", "08:00"))

        val states = listOf("06:59", "07:00", "07:59", "08:00").map { covered(set, MADRID, ms("2026-01-06T$it")) }

        assertEquals(listOf(true, true, true, false), states)
    }

    @Test
    fun `TC-004 disabled, empty and never fetched schedules leave the kiosk normal with no change armed`() {
        val outcomes = listOf<KioskRig.() -> Unit>(
            { store(S("mon", "10:00", "11:00", enabled = false)) },
            { store() },
            {},
        ).mapIndexed { i, setUp ->
            val rig = KioskRig(tmp.newFolder("case$i"), "2026-01-05T10:30")
            rig.setUp()
            rig.controller.reevaluate()
            listOf(rig.visible, rig.alarm.arms, rig.alarm.cancels)
        }

        assertEquals(List(3) { listOf(false, emptyList<Pair<Long, Boolean>>(), 1) }, outcomes)
    }

    @Test
    fun `TC-004 a disabled schedule is never covered and has no change`() {
        val set = listOf(S("mon", "10:00", "11:00", enabled = false))

        assertEquals(
            listOf<Any?>(false, null),
            listOf(covered(set, MADRID, ms("2026-01-05T10:30")), nextChange(set, MADRID, ms("2026-01-05T09:00"))),
        )
    }

    @Test
    fun `TC-005 on the spring-forward day the slot starts at the jump to 03 00`() {
        val set = listOf(S("sun", "02:30", "04:00"))

        // 29 March 2026: 02:00 CET jumps to 03:00 CEST at 01:00 UTC; 02:30 does not exist.
        val seen = listOf(
            covered(set, MADRID, utc("2026-03-29T00:59:00Z")),
            covered(set, MADRID, utc("2026-03-29T01:00:00Z")),
            nextChange(set, MADRID, utc("2026-03-29T00:00:00Z")),
        )

        assertEquals(listOf<Any?>(false, true, utc("2026-03-29T01:00:00Z")), seen)
    }

    @Test
    fun `TC-005 on the autumn day the slot starts at the first 02 30`() {
        val set = listOf(S("sun", "02:30", "04:00"))

        // 25 October 2026: 02:30 happens at 00:30 UTC (CEST) and again at 01:30 UTC (CET).
        val seen = listOf(
            covered(set, MADRID, utc("2026-10-25T00:29:00Z")),
            covered(set, MADRID, utc("2026-10-25T00:30:00Z")),
            nextChange(set, MADRID, utc("2026-10-25T00:00:00Z")),
        )

        assertEquals(listOf<Any?>(false, true, utc("2026-10-25T00:30:00Z")), seen)
    }
}
