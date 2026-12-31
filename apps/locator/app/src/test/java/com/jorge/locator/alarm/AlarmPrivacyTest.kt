package com.jorge.locator.alarm

import com.jorge.locator.alerts.DialOutcome
import com.jorge.locator.alerts.Dialer
import com.jorge.locator.alerts.SendOutcome
import com.jorge.locator.alerts.SmsSender
import com.jorge.locator.antitheft.ACTIVE_1405
import com.jorge.locator.antitheft.ACTIVE_BODY
import com.jorge.locator.antitheft.antiTheftTest
import com.jorge.locator.antitheft.locatorFile
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.util.concurrent.CopyOnWriteArrayList
import com.jorge.locator.antitheft.json as antiTheftJson

class AlarmPrivacyTest {
    private class CountingSms : SmsSender {
        val sent = CopyOnWriteArrayList<String>()

        override fun send(number: String, text: String): SendOutcome {
            sent += number
            return SendOutcome.Sent(1_700_000_000_000L)
        }
    }

    private class CountingDialer : Dialer {
        val dialled = CopyOnWriteArrayList<String>()

        override fun dial(number: String): DialOutcome {
            dialled += number
            return DialOutcome.Dialing(1_700_000_000_000L)
        }

        override fun hangUp() = Unit
    }

    @Test
    fun `TC-120 a whole alarm sends only acks and reports, with allowed keys, and runs nothing else`() = alarmTest {
        val sms = CountingSms()
        val dialer = CountingDialer()
        val (side, socket) = connected()

        socket.send(alarmCommand(12, "SOUND_ALARM"))
        val soundAck = side.nextMessage()
        reports.pinFailed(3, 1_700_000_100_000L)
        socket.send(alarmCommand(13, "STOP_ALARM"))
        val stopAck = side.nextMessage()
        reports.stopped(3, StopReason.PIN)
        quietly()

        val allowedPaths = setOf("/ws/$DEVICE", "/commands/$DEVICE", ACK_PATH, REPORTS_PATH)
        val allowedKeys = setOf("id", "status", "type", "alarm_id", "reason", "at")
        val bodies = listOfNotNull(soundAck, stopAck) + api.seen.map { it.body }.filter { it.isNotEmpty() }
        val keys = bodies.flatMap { Json.parseToJsonElement(it).jsonObject.keys }.toSet()
        assertEquals(
            listOf(true, true, true, emptyList<String>(), emptyList<String>(), emptyList<String>(), 2),
            listOf(
                api.seen.all { it.path in allowedPaths },
                allowedKeys.containsAll(keys),
                listOf(soundAck, stopAck) == listOf("""{"id":12,"status":"ok"}""", """{"id":13,"status":"ok"}"""),
                others.runs.toList(),
                sms.sent.toList(),
                dialer.dialled.toList(),
                api.reports.size,
            ),
        )
    }

    @Test
    fun `TC-121 an alarm command leaves the anti-theft line unchanged and issues no anti-theft query`() =
        antiTheftTest {
            api.statusAnswers += antiTheftJson(200, ACTIVE_BODY)
            open()
            val before = section
            val queriesBefore = api.requests.size

            val ack = alarmTest {
                val (side, socket) = connected()
                socket.send(alarmCommand(12, "SOUND_ALARM"))
                val answer = side.nextMessage()
                quietly()
                answer to others.runs.toList()
            }

            assertEquals(
                listOf(ACTIVE_1405, ACTIVE_1405, 1, 1, """{"id":12,"status":"ok"}""" to emptyList<String>()),
                listOf(before, section, queriesBefore, api.requests.size, ack),
            )
        }

    private val alarmTests: List<File>
        get() = locatorFile("src/test/java/com/jorge/locator/alarm").listFiles { f -> f.extension == "kt" }!!.toList()

    /** The README section of the alarm: from the first line naming `SOUND_ALARM` to the next heading. */
    private fun readmeSection(): String {
        val lines = locatorFile("../README.md").readLines()
        val start = lines.indexOfFirst { "SOUND_ALARM" in it }
        assertTrue("the README names SOUND_ALARM", start >= 0)
        val headingStart = (start downTo 0).first { lines[it].startsWith("#") }
        val end = (start + 1 until lines.size).firstOrNull { lines[it].startsWith("#") } ?: lines.size
        return lines.subList(headingStart, end).joinToString("\n")
    }

    @Test
    fun `TC-122 the alarm tests and README section use only fake ids, times and no real-looking data`() {
        val texts = alarmTests.map { file ->
            file.readLines()
                .filterNot { it.startsWith("import ") || it.startsWith("package ") }
                .joinToString("\n")
        } + readmeSection()
        val forbidden = listOf(
            Regex("""\b\p{XDigit}{2}(:\p{XDigit}{2}){7,}\b"""),
            Regex("""\b\p{XDigit}{40,}\b"""),
            Regex("""\+\d{8,}"""),
            Regex("""-?\b\d{1,3}\.\d{5,}\b"""),
            Regex("""\b[a-z0-9-]+\.(com|net|org|es|io|dev)\b"""),
        )
        val epochs = Regex("""\b1\d{12}\b""")
        val devices = Regex(""""(dev[a-z0-9-]*)"""")

        val problems = texts.flatMap { text ->
            forbidden.flatMap { r -> r.findAll(text).map { it.value }.toList() } +
                epochs.findAll(text).map { it.value }.filterNot { it.startsWith("1700") }.toList() +
                devices.findAll(text).map { it.groupValues[1] }.filterNot { it.startsWith("dev-") }.toList()
        }

        assertEquals(emptyList<String>(), problems)
    }

    @Test
    fun `TC-123 the README documents the alarm commands, reports and their limits`() {
        val readme = locatorFile("../README.md").readText()
        val terms = listOf(
            "SOUND_ALARM",
            "STOP_ALARM",
            "alarm_id",
            "POST /anti-theft-alarm/{device}/reports",
            "STOPPED",
            "PIN_FAILED",
            "timeout",
            "`pin`",
            "mode_ended",
        )

        val missing = terms.filterNot { it in readme }
        val section = readmeSection().lowercase()

        assertEquals(
            listOf(emptyList<String>(), true, true),
            listOf(missing, "error" in section, "sms" in section && ("llamada" in section || "call" in section)),
        )
    }
}
