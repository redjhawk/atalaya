package com.jorge.locator.kiosk

import okhttp3.mockwebserver.MockResponse
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/** LOCK, UNLOCK and RELOAD_LOCK_SCHEDULES through the real command channel and a local server. */
class KioskCommandTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private val rigs = mutableListOf<KioskChannelRig>()

    private fun device(start: String, vararg schedules: LockSchedule): KioskChannelRig {
        val rig = KioskRig(tmp.newFolder(), start)
        if (schedules.isNotEmpty()) rig.store(*schedules)
        return KioskChannelRig(tmp.newFolder(), rig).also { rigs += it }
    }

    @After
    fun stop() = rigs.forEach { it.close() }

    @Test
    fun `TC-012 a manual LOCK shows the kiosk and a manual UNLOCK hides it, each acked ok`() {
        val d = device("2026-01-05T16:00")
        val (side, socket) = d.connected()

        socket.send(command(1, "LOCK", "manual"))
        val lockAck = side.nextMessage()
        val afterLock = d.rig.visible
        socket.send(command(2, "UNLOCK", "manual"))
        val unlockAck = side.nextMessage()

        assertEquals(
            listOf<Any?>("""{"id":1,"status":"ok"}""", true, """{"id":2,"status":"ok"}""", false),
            listOf(lockAck, afterLock, unlockAck, d.rig.visible),
        )
    }

    @Test
    fun `TC-013 schedule and manual reasons have the same effect`() {
        val d = device("2026-01-05T16:00")
        val (side, socket) = d.connected()

        val states = listOf(
            command(1, "LOCK", "schedule"),
            command(2, "UNLOCK", "schedule"),
            command(3, "LOCK", "manual"),
            command(4, "UNLOCK", "manual"),
        ).map {
            socket.send(it)
            side.nextMessage() to d.rig.visible
        }

        assertEquals(
            listOf(
                """{"id":1,"status":"ok"}""" to true,
                """{"id":2,"status":"ok"}""" to false,
                """{"id":3,"status":"ok"}""" to true,
                """{"id":4,"status":"ok"}""" to false,
            ),
            states,
        )
    }

    @Test
    fun `TC-015 a LOCK whose connection dropped is acked over HTTP`() {
        val d = device("2026-01-05T16:00")
        val started = CountDownLatch(1)
        val gate = CountDownLatch(1)
        d.rig.surface.beforeShow = {
            started.countDown()
            gate.await(5, TimeUnit.SECONDS)
        }
        d.api.commands.pendingAnswers += pending(command(3, "LOCK", "manual"))
        val (_, socket) = d.connected()
        assertTrue(started.await(5, TimeUnit.SECONDS))

        socket.close(1001, null)
        waitFor { d.channel.state != com.jorge.locator.commands.ChannelState.CONNECTED }
        gate.countDown()

        assertEquals("""{"id":3,"status":"ok"}""", d.api.commands.nextAck())
    }

    @Test
    fun `TC-016 a refused show is acked error and the LOCK is applied on the next re-application`() {
        val d = device("2026-01-05T16:00")
        d.rig.surface.allowShow = false
        val (side, socket) = d.connected()

        socket.send(command(4, "LOCK", "manual"))
        val ack = side.nextMessage()
        d.rig.surface.allowShow = true
        d.rig.controller.reevaluate()

        assertEquals("""{"id":4,"status":"error"}""" to true, ack to d.rig.visible)
    }

    @Test
    fun `TC-018 a LOCK delivered again is acked again without a second show`() {
        val d = device("2026-01-05T16:00")
        val (side, socket) = d.connected()
        socket.send(command(1, "LOCK", "manual"))
        val first = side.nextMessage()
        socket.send(command(1, "LOCK", "manual"))
        val second = side.nextMessage()

        socket.close(1001, null)
        waitFor { d.scheduler.pending() == 1 }
        d.api.commands.pendingAnswers += pending(command(1, "LOCK", "manual"))
        val again = d.accept()
        d.scheduler.runNext()
        val third = again.nextMessage()

        assertEquals(
            listOf<Any?>(List(3) { """{"id":1,"status":"ok"}""" }, 1),
            listOf(listOf(first, second, third), d.rig.surface.shows),
        )
    }

    @Test
    fun `TC-025 RELOAD_LOCK_SCHEDULES stores the new set, ends the order and is acked ok`() {
        val d = device("2026-01-05T10:30")
        d.rig.controller.lock()
        d.api.scheduleAnswers +=
            schedulesBody("""{"schedules":[{"days":["mon"],"start":"10:00","end":"11:00","enabled":true}]}""")
        val (side, socket) = d.connected()

        socket.send(command(5, "RELOAD_LOCK_SCHEDULES"))
        val ack = side.nextMessage()

        assertEquals(listOf<Any?>("""{"id":5,"status":"ok"}""", true), listOf(ack, d.rig.visible))
    }

    @Test
    fun `TC-025 RELOAD_LOCK_SCHEDULES ends a LOCK even when the new set does not cover now`() {
        val d = device("2026-01-05T10:30")
        d.rig.controller.lock()
        d.api.scheduleAnswers +=
            schedulesBody("""{"schedules":[{"days":["mon"],"start":"12:00","end":"13:00","enabled":true}]}""")
        val (side, socket) = d.connected()

        socket.send(command(5, "RELOAD_LOCK_SCHEDULES"))
        val ack = side.nextMessage()
        val now = d.rig.visible
        val inNewSlot = d.rig.reach("2026-01-05T12:00")

        assertEquals(listOf<Any?>("""{"id":5,"status":"ok"}""", false, true), listOf(ack, now, inNewSlot))
    }

    @Test
    fun `TC-026 a failed RELOAD_LOCK_SCHEDULES keeps the set and the order and is acked error`() {
        val d = device("2026-01-05T16:00", S("mon", "10:00", "11:00"))
        d.rig.controller.lock()
        d.api.scheduleAnswers += MockResponse().setResponseCode(500)
        val (side, socket) = d.connected()

        socket.send(command(6, "RELOAD_LOCK_SCHEDULES"))
        val ack = side.nextMessage()
        // The LOCK still rules until the stored slot's next boundary (Monday 12 at 10:00), then the slot ends at 11:00.
        val kept = listOf(d.rig.visible, d.rig.reach("2026-01-05T23:00"), d.rig.reach("2026-01-12T11:00"))

        assertEquals(listOf<Any?>("""{"id":6,"status":"error"}""", listOf(true, true, false)), listOf(ack, kept))
    }

    @Test
    fun `TC-026 a RELOAD_LOCK_SCHEDULES without connection to the schedules is acked error`() {
        val d = device("2026-01-05T16:00", S("mon", "10:00", "11:00"))
        d.rig.controller.lock()
        d.api.scheduleAnswers += MockResponse().setSocketPolicy(okhttp3.mockwebserver.SocketPolicy.DISCONNECT_AT_START)
        val (side, socket) = d.connected()

        socket.send(command(7, "RELOAD_LOCK_SCHEDULES"))

        assertEquals("""{"id":7,"status":"error"}""" to true, side.nextMessage() to d.rig.visible)
    }
}
