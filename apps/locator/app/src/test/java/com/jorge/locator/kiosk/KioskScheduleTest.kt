package com.jorge.locator.kiosk

import com.jorge.locator.location.Battery
import kotlinx.coroutines.runBlocking
import okhttp3.OkHttpClient
import okhttp3.mockwebserver.MockWebServer
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class KioskScheduleTest {
    @get:Rule
    val tmp = TemporaryFolder()

    @Test
    fun `TC-001 a slot shows the kiosk from its start to its end without any network`() {
        val server = MockWebServer()
        server.start()
        val rig = KioskRig(tmp.root, "2026-01-05T09:00")
        rig.store(S("mon", "10:00", "11:00"))

        val states = listOf("2026-01-05T09:59", "2026-01-05T10:00", "2026-01-05T11:00").map { rig.reach(it) }
        val requests = server.requestCount
        server.shutdown()

        assertEquals(listOf(false, true, false) to 0, states to requests)
    }

    @Test
    fun `TC-002 a slot that crosses midnight ends the next morning and only starts on its days`() {
        val rig = KioskRig(tmp.root, "2026-01-05T12:00")
        rig.store(S("mon", "22:00", "07:00"))

        val states = listOf(
            "2026-01-05T21:59",
            "2026-01-05T22:00",
            "2026-01-06T06:59",
            "2026-01-06T07:00",
            "2026-01-06T22:00",
        ).map { rig.reach(it) }

        assertEquals(listOf(false, true, true, false, false), states)
    }

    @Test
    fun `TC-008 a LOCK ends at the next schedule change and the schedule rules after it`() {
        val rig = KioskRig(tmp.root, "2026-01-05T15:00")
        rig.store(S("mon", "22:00", "07:00"))
        rig.controller.lock()
        val afterLock = rig.visible

        val states = listOf(afterLock, rig.reach("2026-01-05T22:00"), rig.reach("2026-01-06T07:00"))

        assertEquals(listOf(true, true, false), states)
    }

    @Test
    fun `TC-017 an UNLOCK in a slot rules until the next start`() {
        val rig = KioskRig(tmp.root, "2026-01-05T23:00")
        rig.store(S("daily", "22:00", "07:00"))
        rig.controller.unlock()
        val afterUnlock = rig.visible

        val states = listOf(afterUnlock, rig.reach("2026-01-06T07:00"), rig.reach("2026-01-06T22:00"))

        assertEquals(listOf(false, false, true), states)
    }

    @Test
    fun `TC-017 a LOCK outside a slot rules until the slot starts, which then keeps the kiosk until its end`() {
        val rig = KioskRig(tmp.root, "2026-01-07T15:00")
        rig.store(S("daily", "22:00", "07:00"))
        rig.controller.lock()
        val afterLock = rig.visible

        val states = listOf(
            afterLock,
            rig.reach("2026-01-07T21:59"),
            rig.reach("2026-01-07T22:00"),
            rig.reach("2026-01-08T06:59"),
            rig.reach("2026-01-08T07:00"),
        )

        assertEquals(listOf(true, true, true, true, false), states)
    }

    @Test
    fun `TC-042 night without network, then a reboot inside the slot`() = runBlocking {
        val server = MockWebServer()
        server.start()
        val dead = server.url("/")
        server.shutdown()
        val http = OkHttpClient()
        val rig = KioskRig(tmp.root, "2026-01-05T22:00")
        rig.store(S("mon-fri", "22:00", "07:00"))
        Kiosk(rig.controller) { LockSchedulesHttp(http).fetch(dead, DEVICE) }.onServiceStarted()
        val atNight = rig.visible
        val shown = kioskTexts(rig.clock.nowMs, MADRID, Battery(85, false)).time
        val morning = rig.reach("2026-01-06T07:00")

        rig.at("2026-01-06T23:30")
        rig.recreate()
        Kiosk(rig.controller) { LockSchedulesHttp(http).fetch(dead, DEVICE) }.onServiceStarted()

        assertEquals(listOf<Any>(true, "22:00", false, true), listOf(atNight, shown, morning, rig.visible))
    }
}
