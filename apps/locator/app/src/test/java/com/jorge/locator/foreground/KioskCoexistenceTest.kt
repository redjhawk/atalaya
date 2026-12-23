package com.jorge.locator.foreground

import com.jorge.locator.FakePermissionState
import com.jorge.locator.commands.CommandExecutor
import com.jorge.locator.kiosk.KioskChannelRig
import com.jorge.locator.kiosk.KioskRig
import com.jorge.locator.kiosk.command
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.util.concurrent.atomic.AtomicInteger

/** The service, its one-shot and its commands behave the same with the kiosk visible or hidden (FR-KIOSK-029). */
class KioskCoexistenceTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private fun run(kioskVisible: Boolean): List<Any?> {
        val rig = KioskRig(tmp.newFolder(), "2026-01-05T16:00")
        if (kioskVisible) rig.controller.lock()
        val device = KioskChannelRig(tmp.newFolder(), rig)
        val fixes = AtomicInteger()
        device.channel.executor = CommandExecutor {
            fixes.incrementAndGet()
            true
        }
        try {
            val (side, socket) = device.connected()
            socket.send(command(1, "REQUEST_LOCATION"))
            val ack = side.nextMessage()

            var texts: List<String> = emptyList()
            runTest {
                val service = ServiceHarness(this, tmp.newFolder(), FakePermissionState(*WITH_PERMISSIONS), hiAfter5s())
                service.start(BOOT)
                service.requestFix()
                service.at(6_000)
                texts = service.surface.visibleTexts
            }
            return listOf(rig.visible, ack, fixes.get(), device.server.requestCount, texts)
        } finally {
            device.close()
        }
    }

    @Test
    fun `TC-040 tracking, one-shot and commands are the same with the kiosk visible and hidden`() {
        val visible = run(kioskVisible = true)
        val hidden = run(kioskVisible = false)

        assertEquals(
            listOf(
                listOf(true, """{"id":1,"status":"ok"}""", 1, 2, listOf(IDLE)),
                listOf(false, """{"id":1,"status":"ok"}""", 1, 2, listOf(IDLE)),
            ),
            listOf(visible, hidden),
        )
    }
}
