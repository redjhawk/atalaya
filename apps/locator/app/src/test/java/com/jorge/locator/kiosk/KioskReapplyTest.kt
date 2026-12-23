package com.jorge.locator.kiosk

import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class KioskReapplyTest {
    @get:Rule
    val tmp = TemporaryFolder()

    @Test
    fun `TC-035 going normal hides the visible kiosk once`() {
        val rig = KioskRig(tmp.root, "2026-01-05T16:00")
        rig.controller.lock()

        rig.controller.unlock()

        assertEquals(false to 1, rig.visible to rig.surface.hides)
    }

    @Test
    fun `TC-035 a re-application shows the kiosk again after the person left it`() {
        val rig = KioskRig(tmp.root, "2026-01-05T16:00")
        rig.controller.lock()
        rig.surface.leave()

        rig.controller.reevaluate()

        assertEquals(true to 2, rig.visible to rig.surface.shows)
    }

    @Test
    fun `TC-035 going normal finishes a kiosk paused behind another screen`() {
        val rig = KioskRig(tmp.root, "2026-01-05T16:00")
        rig.controller.lock()
        rig.surface.leave()

        rig.controller.unlock()

        assertEquals(false to 1, rig.surface.exists to rig.surface.hides)
    }

    @Test
    fun `TC-035 going normal with no kiosk shown hides nothing`() {
        val rig = KioskRig(tmp.root, "2026-01-05T16:00")
        rig.controller.lock()
        rig.controller.unlock()

        rig.controller.unlock()

        assertEquals(false to 1, rig.surface.exists to rig.surface.hides)
    }

    @Test
    fun `TC-036 every decision point applies the decided state exactly once`() {
        val triggers = listOf<Pair<String, KioskRig.() -> Unit>>(
            // Schedule change: the alarm fires at the start of the slot.
            "2026-01-05T09:00" to {
                store(S("mon", "10:00", "11:00"))
                controller.reevaluate()
                reach("2026-01-05T10:00")
            },
            "2026-01-05T16:00" to {
                controller.reevaluate()
                controller.lock()
            },
            // Time change: the clock is set into the slot.
            "2026-01-05T09:00" to {
                store(S("mon", "10:00", "11:00"))
                controller.reevaluate()
                reach("2026-01-05T10:30")
            },
            // Zone change: 21:30 in Madrid is 22:30 in Athens.
            "2026-01-05T21:30" to {
                store(S("daily", "22:00", "07:00"))
                controller.reevaluate()
                zone.current = ATHENS
                controller.reevaluate()
            },
            "2026-01-05T10:30" to {
                controller.reevaluate()
                controller.replaceSchedules(listOf(S("mon", "10:00", "11:00")))
            },
            "2026-01-05T10:30" to {
                store(S("mon", "10:00", "11:00"))
                runBlocking { Kiosk(controller) { null }.onServiceStarted() }
                // The decision before is the start itself; nothing ran earlier.
            },
        )

        val counts = triggers.mapIndexed { i, (start, trigger) ->
            val rig = KioskRig(tmp.newFolder("trigger$i"), start)
            rig.trigger()
            listOf(rig.surface.shows, rig.surface.hides, rig.visible)
        }

        assertEquals(List(6) { listOf<Any>(1, 0, true) }, counts)
    }

    @Test
    fun `TC-038 the kiosk comes back after an alarm or a call covered it`() {
        val rig = KioskRig(tmp.root, "2026-01-05T22:30")
        rig.store(S("mon", "22:00", "07:00"))
        rig.controller.reevaluate()
        rig.surface.leave()

        rig.controller.reevaluate()

        assertEquals(true, rig.visible)
    }
}
