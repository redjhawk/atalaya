package com.jorge.locator.kiosk

import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File

class KioskRestartTest {
    @get:Rule
    val tmp = TemporaryFolder()

    @Test
    fun `TC-020 a LOCK survives a restart with no change in between`() {
        val rig = KioskRig(tmp.root, "2026-01-05T15:00")
        rig.store(S("daily", "22:00", "07:00"))
        rig.controller.lock()

        rig.at("2026-01-05T18:00")
        rig.recreate()
        rig.controller.reevaluate()

        assertEquals(true, rig.visible)
    }

    @Test
    fun `TC-021 an order is dropped on restart when a change happened in between`() {
        val rig = KioskRig(tmp.root, "2026-01-05T21:00")
        rig.store(S("daily", "22:00", "07:00"))
        rig.controller.unlock()

        rig.at("2026-01-05T23:00")
        rig.recreate()
        rig.controller.reevaluate()

        assertEquals(true, rig.visible)
    }

    @Test
    fun `TC-028 stored schedules still apply after a restart without server`() {
        val rig = KioskRig(tmp.root, "2026-01-05T10:30")
        rig.store(S("mon", "10:00", "11:00"))

        rig.recreate()
        rig.controller.reevaluate()

        assertEquals(true, rig.visible)
    }

    @Test
    fun `TC-028 a corrupted schedules file counts as none and a later set rewrites it`() {
        val rig = KioskRig(tmp.root, "2026-01-05T10:30")
        File(tmp.root, "lock-schedules.json").writeBytes(byteArrayOf(0x00, 0x7f, 0x13, 0x22, 0x5b))
        rig.controller.reevaluate()
        val corrupted = rig.visible

        rig.controller.replaceSchedules(listOf(S("mon", "10:00", "11:00")))
        rig.recreate()
        rig.controller.reevaluate()

        assertEquals(false to true, corrupted to rig.visible)
    }
}
