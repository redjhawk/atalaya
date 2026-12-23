package com.jorge.locator.kiosk

import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class KioskAlarmTest {
    @get:Rule
    val tmp = TemporaryFolder()

    @Test
    fun `TC-006 an exact alarm is armed at the next change and re-armed after it fires`() {
        val rig = KioskRig(tmp.root, "2026-01-05T10:30")
        rig.store(S("mon", "10:00", "11:00"))
        rig.controller.reevaluate()
        val armed = rig.alarm.last

        val visibleAfterFire = rig.reach("2026-01-05T11:00")

        assertEquals(
            listOf<Any?>(ms("2026-01-05T11:00") to true, false, ms("2026-01-12T10:00") to true),
            listOf(armed, visibleAfterFire, rig.alarm.last),
        )
    }

    @Test
    fun `TC-007 without the exact-alarm permission an inexact alarm is armed and the change still applies`() {
        val rig = KioskRig(tmp.root, "2026-01-05T10:30")
        rig.alarm.exactAllowed = false
        rig.store(S("mon", "10:00", "11:00"))
        rig.controller.reevaluate()
        val armed = rig.alarm.last

        val visibleAfterFire = rig.reach("2026-01-05T11:00")

        assertEquals(listOf<Any?>(ms("2026-01-05T11:00") to false, false), listOf(armed, visibleAfterFire))
    }

    @Test
    fun `TC-011 a zone change re-arms the alarm at the next change in the new zone`() {
        val rig = KioskRig(tmp.root, "2026-01-05T23:00")
        rig.store(S("daily", "22:00", "07:00"))
        rig.controller.reevaluate()
        val before = rig.alarm.last

        rig.zone.current = ATHENS
        rig.controller.reevaluate()

        assertEquals(
            listOf(ms("2026-01-06T07:00", MADRID) to true, ms("2026-01-06T07:00", ATHENS) to true),
            listOf(before, rig.alarm.last),
        )
    }
}
