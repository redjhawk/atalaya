package com.jorge.locator.alarm

import com.jorge.locator.commands.WireAck
import com.jorge.locator.commands.ChannelState
import kotlinx.coroutines.CompletableDeferred
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

class AlarmCommandTest {
    private val sound12 = alarmCommand(12, "SOUND_ALARM")
    private val stop13 = alarmCommand(13, "STOP_ALARM", createdAt = 1_700_000_300_000L)

    @Test
    fun `TC-101 a pending SOUND_ALARM from the command list sounds alarm 3 once and is acked ok`() = alarmTest {
        api.commands.pendingAnswers += commandList(sound12)

        val (side, _) = connected()
        val ack = nextAck(side)
        quietly()

        assertEquals(listOf("""{"id":12,"status":"ok"}""", listOf("sound:3")), listOf(ack, alarm.calls.toList()))
    }

    @Test
    fun `TC-102 a SOUND_ALARM frame sounds alarm 3 and is acked ok over the same socket only`() = alarmTest {
        val (side, socket) = connected()

        socket.send(sound12)
        val ack = side.nextMessage()
        quietly()

        assertEquals(
            listOf("""{"id":12,"status":"ok"}""", listOf("sound:3"), 0),
            listOf(ack, alarm.calls.toList(), api.httpAcks.size),
        )
    }

    @Test
    fun `TC-102 a SOUND_ALARM whose socket closed before the ack is acked over HTTP`() = alarmTest {
        val started = CountDownLatch(1)
        val gate = CountDownLatch(1)
        alarm.soundAnswer = {
            started.countDown()
            gate.await(5, TimeUnit.SECONDS)
            true
        }
        val (_, socket) = connected()

        socket.send(sound12)
        assertTrue(started.await(5, TimeUnit.SECONDS))
        socket.close(1001, null)
        waitFor { channel.state != ChannelState.CONNECTED }
        gate.countDown()

        assertEquals("""{"id":12,"status":"ok"}""", api.commands.nextAck())
    }

    @Test
    fun `TC-103 a STOP_ALARM frame stops alarm 3 once and is acked ok`() = alarmTest {
        val (side, socket) = connected()

        socket.send(stop13)
        val ack = side.nextMessage()
        quietly()

        assertEquals(listOf("""{"id":13,"status":"ok"}""", listOf("stop:3")), listOf(ack, alarm.calls.toList()))
    }

    @Test
    fun `TC-103 a pending STOP_ALARM from the command list stops alarm 3 once and is acked ok`() = alarmTest {
        api.commands.pendingAnswers += commandList(stop13)

        val (side, _) = connected()
        val ack = nextAck(side)
        quietly()

        assertEquals(listOf("""{"id":13,"status":"ok"}""", listOf("stop:3")), listOf(ack, alarm.calls.toList()))
    }

    @Test
    fun `TC-103 STOP_ALARM is acked only after the siren answers`() = alarmTest {
        val gate = CompletableDeferred<Unit>()
        alarm.stopAnswer = {
            gate.await()
            StopOutcome.STOPPED
        }
        val (side, socket) = connected()

        socket.send(stop13)
        val early = side.received.poll(300, TimeUnit.MILLISECONDS)
        gate.complete(Unit)
        val late = side.nextMessage()

        assertEquals(listOf(null, """{"id":13,"status":"ok"}"""), listOf(early, late))
    }

    @Test
    fun `TC-104 a siren that could not sound, could not stop or threw is acked error and the next command still runs`() =
        alarmTest {
            val (side, socket) = connected()

            alarm.soundAnswer = { false }
            socket.send(alarmCommand(12, "SOUND_ALARM"))
            val couldNotSound = side.nextMessage()
            alarm.stopAnswer = { StopOutcome.FAILED }
            socket.send(alarmCommand(13, "STOP_ALARM"))
            val couldNotStop = side.nextMessage()
            alarm.soundAnswer = { throw IllegalStateException("siren broken") }
            socket.send(alarmCommand(14, "SOUND_ALARM", alarmId = "4"))
            val threw = side.nextMessage()
            alarm.soundAnswer = { true }
            socket.send(alarmCommand(15, "SOUND_ALARM", alarmId = "5"))
            val next = side.nextMessage()

            assertEquals(
                listOf(
                    """{"id":12,"status":"error"}""",
                    """{"id":13,"status":"error"}""",
                    """{"id":14,"status":"error"}""",
                    """{"id":15,"status":"ok"}""",
                ),
                listOf(couldNotSound, couldNotStop, threw, next),
            )
        }

    @Test
    fun `TC-105 without a siren SOUND_ALARM and STOP_ALARM are acked error and nothing else runs`() =
        alarmTest(withAlarm = false) {
            val (side, socket) = connected()

            socket.send(sound12)
            val first = side.nextMessage()
            socket.send(stop13)
            val second = side.nextMessage()
            quietly()

            assertEquals(
                listOf("""{"id":12,"status":"error"}""", """{"id":13,"status":"error"}""", emptyList<String>()),
                listOf(first, second, others.runs.toList()),
            )
        }

    @Test
    fun `TC-106 a SOUND_ALARM delivered again runs the siren once and is acked ok each time`() = alarmTest {
        api.commands.pendingAnswers += commandList(sound12)
        val (side, socket) = connected()
        val first = nextAck(side)

        socket.send(sound12)
        val second = nextAck(side)
        quietly()

        assertEquals(
            listOf("""{"id":12,"status":"ok"}""", """{"id":12,"status":"ok"}""", listOf("sound:3")),
            listOf(first, second, alarm.calls.toList()),
        )
    }

    @Test
    fun `TC-106 a SOUND_ALARM delivered again after a restart runs the siren once`() = alarmTest {
        val (side, socket) = connected()
        socket.send(sound12)
        assertEquals("""{"id":12,"status":"ok"}""", side.nextMessage())
        channel.stop()

        api.commands.pendingAnswers += commandList(sound12)
        val (again, _) = connected(newChannel())
        val repeated = nextAck(again)
        quietly()

        assertEquals(listOf("""{"id":12,"status":"ok"}""", listOf("sound:3")), listOf(repeated, alarm.calls.toList()))
    }

    @Test
    fun `TC-106 a lost ack of SOUND_ALARM is sent again when the connection opens`() = alarmTest {
        val started = CountDownLatch(1)
        val gate = CountDownLatch(1)
        alarm.soundAnswer = {
            started.countDown()
            gate.await(5, TimeUnit.SECONDS)
            true
        }
        val (_, socket) = connected()
        socket.send(sound12)
        assertTrue(started.await(5, TimeUnit.SECONDS))
        socket.close(1001, null)
        waitFor { channel.state != ChannelState.CONNECTED }
        api.commands.ackAnswers += plain(503, "database unavailable\n")
        gate.countDown()
        assertEquals("""{"id":12,"status":"ok"}""", api.commands.nextAck())
        waitFor { acks.unsentCount() == 1 }

        waitFor { scheduler.pending() == 1 }
        val side = accept()
        scheduler.runNext()
        side.socket()

        assertEquals("""{"id":12,"status":"ok"}""", api.commands.nextAck())
    }

    @Test
    fun `TC-106 an alarm ack answered 404 or 409 is not sent again`() = alarmTest {
        api.commands.ackAnswers += plain(404, "command not found\n")
        api.commands.ackAnswers += plain(409, "status conflict\n")
        acks.send(url!!, DEVICE, WireAck(12, "ok"))
        acks.send(url!!, DEVICE, WireAck(13, "ok"))

        connected()
        quietly()

        assertEquals(listOf(0, 2), listOf(acks.unsentCount(), api.httpAcks.size))
    }

    @Test
    fun `TC-107 a SOUND_ALARM without a valid alarm_id is acked error and never reaches the siren`() = alarmTest {
        val (side, socket) = connected()
        val invalid = listOf(null, "\"3\"", "0", "-1", "1.5")

        val answers = invalid.mapIndexed { i, alarmId ->
            socket.send(alarmCommand(30L + i, "SOUND_ALARM", alarmId = alarmId))
            side.nextMessage()
        }
        val callsAfterInvalid = alarm.calls.toList()
        socket.send("""{"id":40,"type":"SOUND_ALARM","alarm_id":3,"extra":1,"status":"sent","created_at":1700000001000}""")
        val valid = side.nextMessage()

        assertEquals(
            listOf(
                (30..34).map { """{"id":$it,"status":"error"}""" },
                emptyList<String>(),
                """{"id":40,"status":"ok"}""",
                listOf("sound:3"),
            ),
            listOf(answers, callsAfterInvalid, valid, alarm.calls.toList()),
        )
    }

    @Test
    fun `TC-108 the other command types run their own handlers with or without a stray alarm_id`() = alarmTest {
        val (side, socket) = connected()

        socket.send(alarmCommand(50, "REQUEST_LOCATION", alarmId = null))
        val location = side.nextMessage()
        socket.send(alarmCommand(51, "LOCK", alarmId = null))
        val lock = side.nextMessage()
        socket.send(alarmCommand(52, "UPDATE_CALL_POLICY", alarmId = null))
        val policy = side.nextMessage()
        socket.send(alarmCommand(53, "RELOAD_ANTI_THEFT", alarmId = null))
        val reload = side.nextMessage()
        socket.send(alarmCommand(54, "REQUEST_LOCATION", alarmId = "3"))
        val stray = side.nextMessage()

        assertEquals(
            listOf(
                listOf(
                    """{"id":50,"status":"ok"}""",
                    """{"id":51,"status":"ok"}""",
                    """{"id":52,"status":"ok"}""",
                    """{"id":53,"status":"ok"}""",
                    """{"id":54,"status":"ok"}""",
                ),
                listOf("REQUEST_LOCATION", "LOCK", "UPDATE_CALL_POLICY", "RELOAD_ANTI_THEFT", "REQUEST_LOCATION"),
                emptyList<String>(),
            ),
            listOf(listOf(location, lock, policy, reload, stray), others.runs.toList(), alarm.calls.toList()),
        )
    }

    @Test
    fun `TC-109 alarm commands are not blocked by a running LOCK and every command is acked once`() = alarmTest {
        val lockGate = CompletableDeferred<Unit>()
        others.lockGate = lockGate
        val (side, socket) = connected()

        socket.send(alarmCommand(60, "LOCK", alarmId = null))
        waitFor { "LOCK" in others.runs }
        socket.send(sound12)
        socket.send(stop13)
        socket.send(alarmCommand(61, "RELOAD_ANTI_THEFT", alarmId = null))
        val whileLocked = setOf(side.nextMessage(), side.nextMessage(), side.nextMessage())
        lockGate.complete(Unit)
        val lockAck = side.nextMessage()
        val extra = side.received.poll(300, TimeUnit.MILLISECONDS)

        assertEquals(
            listOf(
                setOf("""{"id":12,"status":"ok"}""", """{"id":13,"status":"ok"}""", """{"id":61,"status":"ok"}"""),
                """{"id":60,"status":"ok"}""",
                null,
                listOf("sound:3", "stop:3"),
            ),
            listOf(whileLocked, lockAck, extra, alarm.calls.toList()),
        )
    }

    @Test
    fun `TC-110 an ack answered 200 with the alarm, 404 or 409 is taken, and 503 or no network keeps it`() =
        alarmTest {
            val base = url!!
            api.commands.ackAnswers +=
                json(200, """{"id":12,"type":"SOUND_ALARM","alarm_id":3,"status":"ok","created_at":1700000001000}""")
            acks.send(base, DEVICE, WireAck(12, "ok"))
            val after200 = acks.unsentCount()
            api.commands.ackAnswers += plain(404, "command not found\n")
            acks.send(base, DEVICE, WireAck(12, "ok"))
            val after404 = acks.unsentCount()
            api.commands.ackAnswers += plain(409, "status conflict\n")
            acks.send(base, DEVICE, WireAck(12, "ok"))
            val after409 = acks.unsentCount()
            api.commands.ackAnswers += plain(503, "database unavailable\n")
            acks.send(base, DEVICE, WireAck(12, "ok"))
            val after503 = acks.unsentCount()
            acks.send(deadUrl(), DEVICE, WireAck(13, "ok"))
            val afterNoNetwork = acks.unsentCount()

            assertEquals(listOf(0, 0, 0, 1, 2), listOf(after200, after404, after409, after503, afterNoNetwork))
        }

    @Test
    fun `TC-111 a STOP_ALARM when nothing is ringing is acked ok and reports nothing`() = alarmTest {
        alarm.stopAnswer = { StopOutcome.NOT_RINGING }
        val (side, socket) = connected()

        socket.send(stop13)
        val ack = side.nextMessage()
        quietly()

        assertEquals(
            listOf("""{"id":13,"status":"ok"}""", listOf("stop:3"), 0),
            listOf(ack, alarm.calls.toList(), api.reports.size),
        )
    }
}
