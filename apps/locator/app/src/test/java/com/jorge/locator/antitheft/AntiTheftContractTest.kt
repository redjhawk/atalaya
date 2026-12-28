package com.jorge.locator.antitheft

import org.junit.Assert.assertEquals
import org.junit.Test

/** Consumer side of `docs/specifications/locator-anti-theft-button/contract.md`. */
class AntiTheftContractTest {
    @Test
    fun `TC-037 the query is a bare GET and the inactive example shows inactive`() = antiTheftTest {
        api.statusAnswers += json(200, INACTIVE_BODY)

        open()

        val get = api.requests.singleOrNull()
        assertEquals(
            listOf("GET", STATUS_PATH, 0L, null, null, "Modo antirrobo: inactivo"),
            listOf(
                get?.method,
                get?.path,
                get?.bodySize,
                get?.getHeader("Authorization"),
                get?.getHeader("Cookie"),
                section.line,
            ),
        )
    }

    @Test
    fun `TC-038 the active example is read as epoch milliseconds`() = antiTheftTest {
        api.statusAnswers += json(200, ACTIVE_BODY)

        open()

        assertEquals("Modo antirrobo: activo hasta 14:05", section.line)
    }

    @Test
    fun `TC-039 the activation is a POST with an empty body and the 201 example shows the end time`() = antiTheftTest {
        api.statusAnswers += json(200, INACTIVE_BODY)
        api.activateAnswers += json(201, ACTIVE_BODY)
        open()

        tapActivate()

        val post = api.requests.lastOrNull()
        assertEquals(
            listOf("POST", ACTIVATE_PATH, 0L, null, null, "Modo antirrobo: activo hasta 14:05"),
            listOf(
                post?.method,
                post?.path,
                post?.bodySize,
                post?.getHeader("Authorization"),
                post?.getHeader("Cookie"),
                section.line,
            ),
        )
    }

    @Test
    fun `TC-040 a 201 then a repeated activation answered 200 both show the same end time`() = antiTheftTest {
        api.statusAnswers += json(200, INACTIVE_BODY)
        api.activateAnswers += json(201, ACTIVE_BODY)
        open()
        tapActivate()
        val first = section
        advance(10 * 60 * 1000L)
        api.statusAnswers += json(200, INACTIVE_BODY)
        api.activateAnswers += json(200, ACTIVE_BODY)
        foreground()

        tapActivate()

        assertEquals(
            Triple(ACTIVE_1405, ACTIVE_1405, 4),
            Triple(first, section, api.requests.size),
        )
    }

    @Test
    fun `TC-041 401 and 503 on the query show could not query`() {
        val shown = listOf(plain(401, ""), plain(503, "database unavailable\n")).map { answer ->
            antiTheftTest {
                api.statusAnswers += answer
                open()
                section
            }
        }

        assertEquals(listOf(QUERY_FAILED, QUERY_FAILED), shown)
    }

    @Test
    fun `TC-041 401 and 503 on the activation show the activation failure`() {
        val shown = listOf(plain(401, ""), plain(503, "database unavailable\n")).map { answer ->
            antiTheftTest {
                api.statusAnswers += json(200, INACTIVE_BODY)
                api.activateAnswers += answer
                open()
                tapActivate()
                section
            }
        }

        assertEquals(listOf(ACTIVATION_FAILED, ACTIVATION_FAILED), shown)
    }

    @Test
    fun `TC-042 inconsistent or malformed bodies are failures on both routes`() = antiTheftTest {
        val bodies = listOf(
            """{"active":true}""",
            """{"active":true,"ends_at":null}""",
            """{"active":false,"ends_at":1893499500000}""",
            """{"active":"yes","ends_at":null}""",
            """{"active":true,"ends_at":"2030-01-01T12:05:00Z"}""",
            "[]",
            "",
            "not json",
        )

        val replies = bodies.flatMap { body ->
            api.statusAnswers += json(200, body)
            api.activateAnswers += json(200, body)
            api.activateAnswers += json(201, body)
            listOf(client.status(url, DEVICE), client.activate(url, DEVICE), client.activate(url, DEVICE))
        }

        assertEquals(List(bodies.size * 3) { AntiTheftReply.Failed }, replies)
    }

    @Test
    fun `TC-042 consistent bodies are accepted and unknown fields ignored`() = antiTheftTest {
        val bodies = listOf(INACTIVE_BODY, ACTIVE_BODY, """{"active":true,"ends_at":1893499500000,"extra":"x"}""")

        val replies = bodies.flatMap { body ->
            api.statusAnswers += json(200, body)
            api.activateAnswers += json(201, body)
            listOf(client.status(url, DEVICE), client.activate(url, DEVICE))
        }

        assertEquals(
            listOf(
                AntiTheftReply.Inactive,
                AntiTheftReply.Inactive,
                AntiTheftReply.Active(ENDS_AT),
                AntiTheftReply.Active(ENDS_AT),
                AntiTheftReply.Active(ENDS_AT),
                AntiTheftReply.Active(ENDS_AT),
            ),
            replies,
        )
    }

    @Test
    fun `TC-043 the query accepts only 200 and the activation only 200 and 201`() = antiTheftTest {
        val statuses = listOf(200, 201, 202, 204, 301, 404, 500)

        val replies = statuses.map { code ->
            val answer = { if (code == 204) json(204, "") else json(code, ACTIVE_BODY) }
            api.statusAnswers += answer()
            api.activateAnswers += answer()
            Triple(code, client.status(url, DEVICE), client.activate(url, DEVICE))
        }

        val active = AntiTheftReply.Active(ENDS_AT)
        val failed = AntiTheftReply.Failed
        assertEquals(
            listOf(
                Triple(200, active, active),
                Triple(201, failed, active),
                Triple(202, failed, failed),
                Triple(204, failed, failed),
                Triple(301, failed, failed),
                Triple(404, failed, failed),
                Triple(500, failed, failed),
            ),
            replies,
        )
    }

    @Test
    fun `TC-044 the device id is percent-encoded in both paths`() = antiTheftTest(deviceId = "device/ex 1") {
        api.statusAnswers += json(200, INACTIVE_BODY)
        api.activateAnswers += json(201, ACTIVE_BODY)
        open()

        tapActivate()

        assertEquals(
            listOf("GET /anti-theft-status/device%2Fex%201", "POST /anti-theft-status/device%2Fex%201/activate"),
            api.methodsAndPaths,
        )
    }

    @Test
    fun `TC-044 a timed-out activation is never sent again without a new tap`() = antiTheftTest(timeoutMs = 300) {
        api.statusAnswers += json(200, INACTIVE_BODY)
        api.activateAnswers += noAnswer()
        open()
        tapActivate()
        api.activateAnswers += json(201, ACTIVE_BODY)
        api.statusAnswers += json(200, INACTIVE_BODY)

        advance(5 * 60 * 1000L)
        foreground()

        assertEquals(
            listOf("GET $STATUS_PATH", "POST $ACTIVATE_PATH", "GET $STATUS_PATH") to INACTIVE,
            api.methodsAndPaths to section,
        )
    }
}
