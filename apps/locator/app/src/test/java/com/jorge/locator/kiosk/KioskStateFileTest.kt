package com.jorge.locator.kiosk

import com.jorge.locator.FakeClock
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File
import java.util.Collections
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean

/** The kiosk state file the agent follows (#192, contract agent-kiosk-hardening 1). 5 January 2026 is a Monday. */
class KioskStateFileTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private val channels = mutableListOf<KioskChannelRig>()

    @After
    fun stop() = channels.forEach { it.close() }

    private val night = S("daily", "22:00", "07:00")
    private val valid = setOf("LOCKED\n", "NORMAL\n")
    private val allowedNames = setOf("kiosk-state", "lock-schedules.json", "lock-order.json")

    private fun rig(start: String, vararg schedules: LockSchedule, dir: File = tmp.newFolder()): KioskRig =
        KioskRig(dir, start).also { if (schedules.isNotEmpty()) it.store(*schedules) }

    @Test
    fun `TC-501 a locked evaluation publishes exactly LOCKED and a newline`() {
        val r = rig("2026-01-05T22:30", night)

        r.controller.reevaluate()

        assertEquals("LOCKED\n", r.published)
    }

    @Test
    fun `TC-501 the locked file is seven bytes without BOM`() {
        val r = rig("2026-01-05T22:30", night)

        r.controller.reevaluate()

        assertEquals(listOf<Byte>(76, 79, 67, 75, 69, 68, 10), r.stateFile.takeIf { it.isFile }?.readBytes()?.toList())
    }

    @Test
    fun `TC-502 an unlocked evaluation publishes exactly NORMAL and a newline, also with no schedules`() {
        val withSchedule = rig("2026-01-05T12:00", night)
        val withoutSchedules = rig("2026-01-05T12:00")

        withSchedule.controller.reevaluate()
        withoutSchedules.controller.reevaluate()

        assertEquals(listOf("NORMAL\n", "NORMAL\n"), listOf(withSchedule.published, withoutSchedules.published))
    }

    @Test
    fun `TC-503 the file follows both schedule boundaries`() {
        val r = rig("2026-01-05T21:00", night)

        r.controller.reevaluate()
        val before = r.published
        r.reach("2026-01-05T22:00")
        val atStart = r.published
        r.reach("2026-01-06T07:00")

        assertEquals(listOf("NORMAL\n", "LOCKED\n", "NORMAL\n"), listOf(before, atStart, r.published))
    }

    @Test
    fun `TC-504 the file changes before the kiosk is shown or hidden`() {
        val r = rig("2026-01-05T22:30", night)
        var atShow: String? = "not called"
        var atHide: String? = "not called"
        r.surface.beforeShow = { atShow = r.published }
        r.surface.beforeHide = { atHide = r.published }

        r.controller.reevaluate()
        r.reach("2026-01-06T07:00")

        assertEquals(listOf("LOCKED\n", "NORMAL\n"), listOf(atShow, atHide))
    }

    @Test
    fun `TC-505 a refused show still publishes LOCKED`() {
        val r = rig("2026-01-05T22:30", night)
        r.surface.allowShow = false

        val shown = r.controller.reevaluate()

        assertEquals(false to "LOCKED\n", shown to r.published)
    }

    @Test
    fun `TC-506 the file follows orders and an order dropped by a schedule change`() {
        val r = rig("2026-01-05T16:00", night)

        r.controller.lock()
        val afterLock = r.published
        r.at("2026-01-05T23:00")
        r.controller.unlock()
        val afterUnlock = r.published
        r.controller.lock()
        r.reach("2026-01-06T07:00")

        assertEquals(listOf("LOCKED\n", "NORMAL\n", "NORMAL\n"), listOf(afterLock, afterUnlock, r.published))
    }

    @Test
    fun `TC-507 a stale value from an earlier process is replaced on the first evaluation`() {
        val normalDir = tmp.newFolder()
        File(normalDir, "kiosk-state").writeText("LOCKED\n")
        val lockedDir = tmp.newFolder()
        File(lockedDir, "kiosk-state").writeText("NORMAL\n")
        val toNormal = rig("2026-01-05T12:00", night, dir = normalDir)
        val toLocked = rig("2026-01-05T22:30", night, dir = lockedDir)

        toNormal.controller.reevaluate()
        toLocked.controller.reevaluate()

        assertEquals(listOf("NORMAL\n", "LOCKED\n"), listOf(toNormal.published, toLocked.published))
    }

    @Test
    fun `TC-508 corrupt or empty prior content is replaced by the decided value`() {
        val cases = listOf(
            Triple("xyz", "2026-01-05T12:00", "NORMAL\n"),
            Triple("", "2026-01-05T22:30", "LOCKED\n"),
            Triple("LOCKED", "2026-01-05T22:30", "LOCKED\n"),
            Triple("NORMAL", "2026-01-05T12:00", "NORMAL\n"),
        )

        val seen = cases.map { (prior, start, _) ->
            val dir = tmp.newFolder()
            File(dir, "kiosk-state").writeText(prior)
            val r = rig(start, night, dir = dir)
            r.controller.reevaluate()
            r.published
        }

        assertEquals(cases.map { it.third }, seen)
    }

    @Test
    fun `TC-509 the file is rewritten only when the decision changes`() {
        val r = rig("2026-01-05T22:30", night)
        r.controller.reevaluate()
        r.stateFile.writeText("sentinel")

        repeat(5) { r.controller.reevaluate() }
        val afterRepeats = r.published
        r.reach("2026-01-06T07:00")

        assertEquals("sentinel" to "NORMAL\n", afterRepeats to r.published)
    }

    @Test
    fun `TC-510 every evaluation leaves only the stores and a valid value, no temporary file`() {
        val r = rig("2026-01-05T21:00", night)
        val steps: List<() -> Unit> = listOf(
            { r.controller.reevaluate() },
            { r.controller.lock() },
            { r.controller.lock() },
            { r.controller.unlock() },
            { r.controller.reevaluate() },
            { r.controller.replaceSchedules(listOf(S("daily", "20:00", "23:00"))) },
            { r.controller.replaceIfDifferent(listOf(S("daily", "20:00", "23:00"))) },
            { r.reach("2026-01-05T23:00") },
        )

        val seen = steps.map { step ->
            step()
            val names = r.dir.list().orEmpty().toSet()
            (names - allowedNames).isEmpty() && r.published in valid
        }

        assertEquals(List(steps.size) { true }, seen)
    }

    @Test
    fun `TC-511 a failing write never blocks the kiosk`() {
        val r = rig("2026-01-05T22:30", night)
        r.stateDir = tmp.newFile("not-a-directory")

        val shown = r.controller.reevaluate()

        assertEquals(listOf(true, true, true), listOf(shown, r.visible, r.alarm.last != null))
    }

    @Test
    fun `TC-511 a failing write never blocks hiding the kiosk`() {
        val r = rig("2026-01-05T22:30", night)
        r.stateDir = tmp.newFile("not-a-directory")
        r.controller.reevaluate()

        val visible = r.reach("2026-01-06T07:00")

        assertEquals(false to 1, visible to r.surface.hides)
    }

    @Test
    fun `TC-512 restarts inside and after the window publish the decision`() {
        val r = rig("2026-01-05T22:00", night)
        r.controller.reevaluate()

        r.recreate()
        r.reach("2026-01-05T23:00")
        val inside = r.published
        r.recreate()
        r.reach("2026-01-06T08:00")

        assertEquals("LOCKED\n" to "NORMAL\n", inside to r.published)
    }

    @Test
    fun `TC-513 zone and time changes publish the new decision`() {
        val r = rig("2026-01-05T21:30", night)
        r.controller.reevaluate()
        val madrid = r.published

        r.zone.current = ATHENS
        r.controller.reevaluate()
        val athens = r.published
        r.at("2026-01-06T12:00")
        r.controller.reevaluate()

        assertEquals(listOf("NORMAL\n", "LOCKED\n", "NORMAL\n"), listOf(madrid, athens, r.published))
    }

    @Test
    fun `TC-514 the file holds one of two literal strings and the feature adds no other file`() {
        val locked = rig("2026-01-05T22:30", night)
        val normal = rig("2026-01-05T12:00", night)

        locked.controller.lock()
        normal.controller.reevaluate()
        val names: Set<String> = listOf(locked.dir, normal.dir).flatMap { it.list().orEmpty().toList() }.toSet()

        assertEquals(
            listOf<Any?>("LOCKED\n", "NORMAL\n", emptySet<String>()),
            listOf(locked.published, normal.published, names - allowedNames),
        )
    }

    @Test
    fun `TC-515 a concurrent reader only ever sees a complete value`() {
        val r = rig("2026-01-05T12:00", night)
        val controller = r.controller
        controller.reevaluate()
        val bad = Collections.synchronizedList(mutableListOf<String?>())
        val running = AtomicBoolean(true)
        val reader = Thread {
            while (running.get()) {
                val text = runCatching { r.stateFile.readBytes().toString(Charsets.UTF_8) }.getOrNull()
                if (text !in valid) bad += text
            }
        }
        val evaluator = Thread { repeat(200) { controller.reevaluate() } }
        val orders = Thread { repeat(200) { if (it % 2 == 0) controller.lock() else controller.unlock() } }

        reader.start()
        evaluator.start()
        orders.start()
        evaluator.join(TimeUnit.SECONDS.toMillis(30))
        orders.join(TimeUnit.SECONDS.toMillis(30))
        running.set(false)
        reader.join(TimeUnit.SECONDS.toMillis(5))

        assertEquals(emptyList<String?>() to "NORMAL\n", bad.toList() to r.published)
    }

    @Test
    fun `TC-521 home pressed while locked brings the kiosk back and the file stays LOCKED`() {
        val r = rig("2026-01-05T22:30", night)
        r.controller.reevaluate()

        r.surface.leave()
        r.controller.reevaluate()

        assertEquals(2 to "LOCKED\n", r.surface.shows to r.published)
    }

    @Test
    fun `TC-522 without the agent the kiosk still locks and unlocks as before`() {
        val r = rig("2026-01-05T16:00")

        val locked = r.controller.lock()
        val visibleLocked = r.visible
        r.controller.unlock()

        assertEquals(
            listOf(true, true, false, 1, 1),
            listOf(locked, visibleLocked, r.visible, r.surface.shows, r.surface.hides),
        )
    }

    @Test
    fun `TC-523 server commands and a schedule reload reach the state file`() {
        val r = rig("2026-01-05T10:30")
        val d = KioskChannelRig(tmp.newFolder(), r).also { channels += it }
        d.api.scheduleAnswers +=
            schedulesBody("""{"schedules":[{"days":["mon"],"start":"10:00","end":"11:00","enabled":true}]}""")
        val (side, socket) = d.connected()

        socket.send(command(1, "LOCK", "manual"))
        side.nextMessage()
        val afterLock = r.published
        socket.send(command(2, "UNLOCK", "manual"))
        side.nextMessage()
        val afterUnlock = r.published
        socket.send(command(3, "RELOAD_LOCK_SCHEDULES"))
        side.nextMessage()

        assertEquals(listOf("LOCKED\n", "NORMAL\n", "LOCKED\n"), listOf(afterLock, afterUnlock, r.published))
    }

    @Test
    fun `TC-524 the application's controller publishes NORMAL on a fresh install`() {
        val dir = tmp.newFolder()
        val controller = kioskController(
            dir,
            FakeClock(ms("2026-01-05T12:00")),
            SettableZone(MADRID),
            FakeKioskSurface(),
            FakeChangeAlarm(),
        )

        controller.reevaluate()

        assertEquals("NORMAL\n", File(dir, "kiosk-state").takeIf { it.isFile }?.readText())
    }
}
