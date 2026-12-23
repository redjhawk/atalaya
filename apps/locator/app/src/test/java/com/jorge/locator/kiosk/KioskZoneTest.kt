package com.jorge.locator.kiosk

import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class KioskZoneTest {
    @get:Rule
    val tmp = TemporaryFolder()

    @Test
    fun `TC-009 a zone change re-evaluates the slot in the new local time`() {
        val rig = KioskRig(tmp.root, "2026-01-05T21:30")
        rig.store(S("daily", "22:00", "07:00"))
        rig.controller.reevaluate()
        val inMadrid = rig.visible

        rig.zone.current = AZORES // 20:30 local
        rig.controller.reevaluate()
        val inAzores = rig.visible
        rig.zone.current = ATHENS // 22:30 local
        rig.controller.reevaluate()

        assertEquals(listOf(false, false, true), listOf(inMadrid, inAzores, rig.visible))
    }

    @Test
    fun `TC-010 setting the clock past a change ends the order in force`() {
        val rig = KioskRig(tmp.root, "2026-01-05T21:00")
        rig.store(S("daily", "22:00", "07:00"))
        rig.controller.unlock()

        assertEquals(true, rig.reach("2026-01-05T22:30"))
    }

    @Test
    fun `TC-010 setting the clock with no change since the order keeps the order`() {
        val rig = KioskRig(tmp.root, "2026-01-05T23:00")
        rig.store(S("daily", "22:00", "07:00"))
        rig.controller.unlock()

        assertEquals(false, rig.reach("2026-01-05T23:30"))
    }
}
