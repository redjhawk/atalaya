package com.jorge.locator.alarm

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject
import org.junit.Assert.assertEquals
import org.junit.Test

private fun keys(body: String): Map<String, JsonElement> = Json.parseToJsonElement(body).jsonObject.toMap()

private fun stoppedBody(alarmId: Int, reason: String): Map<String, JsonElement> =
    mapOf("type" to JsonPrimitive("STOPPED"), "alarm_id" to JsonPrimitive(alarmId), "reason" to JsonPrimitive(reason))

private fun pinBody(alarmId: Int, at: Long): Map<String, JsonElement> =
    mapOf("type" to JsonPrimitive("PIN_FAILED"), "alarm_id" to JsonPrimitive(alarmId), "at" to JsonPrimitive(at))

class AlarmReportTest {
    @Test
    fun `TC-112 a STOPPED timeout report is one JSON POST with exactly its three keys and no credentials`() =
        alarmTest {
            reports.stopped(3, StopReason.TIMEOUT)

            val sent = api.reports.map {
                listOf(
                    it.method,
                    it.path,
                    it.request.getHeader("Content-Type")?.substringBefore(';'),
                    keys(it.body),
                    it.request.getHeader("Authorization"),
                    it.request.getHeader("Cookie"),
                )
            }
            assertEquals(
                listOf(listOf("POST", REPORTS_PATH, "application/json", stoppedBody(3, "timeout"), null, null)),
                sent,
            )
        }

    @Test
    fun `TC-112 a STOPPED report answered 200 is read as the alarm stopped and is done`() = alarmTest {
        api.reportAnswers += json(200, """{"alarm_id":3,"status":"stopped"}""")

        val outcome = reports.stopped(3, StopReason.TIMEOUT)

        assertEquals(listOf(ReportOutcome.Taken(3, "stopped"), 0), listOf(outcome, reports.keptCount()))
    }

    @Test
    fun `TC-113 a PIN_FAILED report carries exactly type, alarm_id and the device time given`() = alarmTest {
        api.reportAnswers += json(200, """{"alarm_id":3,"status":"ringing"}""")

        val outcome = reports.pinFailed(3, 1_700_000_100_000L)

        assertEquals(
            listOf(ReportOutcome.Taken(3, "ringing"), listOf(pinBody(3, 1_700_000_100_000L))),
            listOf(outcome, api.reports.map { keys(it.body) }),
        )
    }

    @Test
    fun `TC-113 a PIN_FAILED at time 0 is sent with at 0`() = alarmTest {
        api.reportAnswers += json(200, """{"alarm_id":3,"status":"ringing"}""")

        reports.pinFailed(3, 0L)

        assertEquals(listOf(pinBody(3, 0L)), api.reports.map { keys(it.body) })
    }

    @Test
    fun `TC-114 each end of an alarm by the device carries its reason`() = alarmTest {
        reports.stopped(3, StopReason.TIMEOUT)
        reports.stopped(4, StopReason.PIN)
        reports.stopped(5, StopReason.MODE_ENDED)

        assertEquals(
            listOf(stoppedBody(3, "timeout"), stoppedBody(4, "pin"), stoppedBody(5, "mode_ended")),
            api.reports.map { keys(it.body) },
        )
    }

    @Test
    fun `TC-114 a stop ordered by the panel sends no STOPPED report`() = alarmTest {
        val (side, socket) = connected()

        socket.send(alarmCommand(13, "STOP_ALARM"))
        val ack = side.nextMessage()
        quietly()

        assertEquals(listOf("""{"id":13,"status":"ok"}""", 0), listOf(ack, api.reports.size))
    }

    @Test
    fun `TC-115 a report answered 400, 404 or 409 is dropped and the next report is sent normally`() = alarmTest {
        api.reportAnswers += plain(400, "invalid report\n")
        api.reportAnswers += plain(404, "alarm not found\n")
        api.reportAnswers += plain(409, "status conflict\n")
        api.reportAnswers += plain(400, "invalid report\n")
        api.reportAnswers += plain(404, "alarm not found\n")
        api.reportAnswers += plain(409, "status conflict\n")

        val outcomes = listOf(
            reports.stopped(3, StopReason.PIN),
            reports.stopped(4, StopReason.PIN),
            reports.stopped(5, StopReason.PIN),
            reports.pinFailed(3, 1_700_000_100_000L),
            reports.pinFailed(4, 1_700_000_100_000L),
            reports.pinFailed(5, 1_700_000_100_000L),
        )
        val next = reports.stopped(6, StopReason.TIMEOUT)
        reports.flush()

        assertEquals(
            listOf(List(6) { ReportOutcome.Dropped }, ReportOutcome.Taken(3, "stopped"), 0, 7),
            listOf(outcomes, next, reports.keptCount(), api.reports.size),
        )
    }

    @Test
    fun `TC-116 a report not taken is kept after 401, 503 and no network and sent again until taken`() = alarmTest {
        val live = url
        api.reportAnswers += plain(401, "unauthorized\n")
        api.reportAnswers += plain(503, "database unavailable\n")

        val first = reports.stopped(3, StopReason.PIN)
        reports.flush()
        val after503 = reports.keptCount()
        url = deadUrl()
        reports.flush()
        val afterNoNetwork = reports.keptCount()
        url = live
        connectivity.comeBack()
        waitFor { reports.keptCount() == 0 }
        reports.flush()

        assertEquals(
            listOf(ReportOutcome.Kept, 1, 1, List(3) { stoppedBody(3, "pin") }),
            listOf(first, after503, afterNoNetwork, api.reports.map { keys(it.body) }),
        )
    }

    @Test
    fun `TC-117 PIN_FAILED reports produced offline are all sent in order, unchanged`() = alarmTest {
        val live = url
        url = deadUrl()
        reports.pinFailed(3, 1_700_000_100_000L)
        reports.pinFailed(3, 1_700_000_050_000L)
        reports.pinFailed(3, 1_700_000_100_000L)

        url = live
        reports.flush()

        assertEquals(
            listOf(pinBody(3, 1_700_000_100_000L), pinBody(3, 1_700_000_050_000L), pinBody(3, 1_700_000_100_000L)),
            api.reports.map { keys(it.body) },
        )
    }

    @Test
    fun `TC-118 without a device id a report makes no request and is sent once enrolment completes`() = alarmTest {
        deviceId = null

        val outcome = reports.stopped(3, StopReason.TIMEOUT)
        val before = api.seen.size
        deviceId = DEVICE
        reports.flush()

        assertEquals(
            listOf(ReportOutcome.Kept, 0, listOf(stoppedBody(3, "timeout"))),
            listOf(outcome, before, api.reports.map { keys(it.body) }),
        )
    }

    @Test
    fun `TC-118 without a device API address a report makes no request and is sent once enrolment completes`() =
        alarmTest {
            val live = url
            url = null

            val outcome = reports.stopped(3, StopReason.TIMEOUT)
            val before = api.seen.size
            url = live
            reports.flush()

            assertEquals(
                listOf(ReportOutcome.Kept, 0, listOf(stoppedBody(3, "timeout"))),
                listOf(outcome, before, api.reports.map { keys(it.body) }),
            )
        }

    @Test
    fun `TC-119 a kept report survives a restart and is sent once`() = alarmTest {
        api.reportAnswers += plain(503, "database unavailable\n")
        reports.stopped(3, StopReason.TIMEOUT)

        val restarted = newReports()
        restarted.flush()
        restarted.flush()

        assertEquals(List(2) { stoppedBody(3, "timeout") }, api.reports.map { keys(it.body) })
    }
}
