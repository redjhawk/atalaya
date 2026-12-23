package com.jorge.locator.kiosk

import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class KioskOrderTest {
    @get:Rule
    val tmp = TemporaryFolder()

    @Test
    fun `TC-014 a LOCK with the kiosk already visible opens no second kiosk`() {
        val rig = KioskRig(tmp.root, "2026-01-05T16:00")
        rig.controller.lock()

        rig.controller.lock()

        assertEquals(true to 1, rig.visible to rig.surface.shows)
    }

    @Test
    fun `TC-014 an UNLOCK with the kiosk hidden changes nothing`() {
        val rig = KioskRig(tmp.root, "2026-01-05T16:00")
        rig.controller.reevaluate()

        val ok = rig.controller.unlock()

        assertEquals(listOf<Any>(true, false, 0), listOf(ok, rig.visible, rig.surface.hides))
    }

    @Test
    fun `TC-019 each order replaces the one in force`() {
        val rig = KioskRig(tmp.root, "2026-01-05T16:00")

        val states = listOf<() -> Boolean>(rig.controller::lock, rig.controller::unlock, rig.controller::lock).map {
            it()
            rig.visible
        }

        assertEquals(listOf(true, false, true), states)
    }

    @Test
    fun `TC-044 a LOCK and two re-applications keep a single kiosk`() {
        val rig = KioskRig(tmp.root, "2026-01-05T22:30")
        rig.store(S("mon", "22:00", "07:00"))
        rig.controller.lock()

        rig.controller.reevaluate()
        rig.controller.reevaluate()

        assertEquals(true to 1, rig.visible to rig.surface.shows)
    }
}
