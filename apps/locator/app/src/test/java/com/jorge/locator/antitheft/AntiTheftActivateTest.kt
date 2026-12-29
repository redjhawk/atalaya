package com.jorge.locator.antitheft

import org.junit.Assert.assertEquals
import org.junit.Test

class AntiTheftActivateTest {
    /** Opens the screen on an inactive answer. */
    private fun AntiTheftRig.inactive() {
        api.statusAnswers += json(200, INACTIVE_BODY)
        open()
    }

    @Test
    fun `TC-026 one tap sends one activation and shows activating without a button while held`() = antiTheftTest {
        inactive()
        api.activateAnswers += json(201, ACTIVE_BODY)

        held(requests = 2) { antiTheft.activate() }
        val meanwhile = section
        release()

        assertEquals(listOf("GET $STATUS_PATH", "POST $ACTIVATE_PATH") to ACTIVATING, api.methodsAndPaths to meanwhile)
    }

    @Test
    fun `TC-026 after the activation the section shows the end time without a button`() = antiTheftTest {
        inactive()
        api.activateAnswers += json(201, ACTIVE_BODY)

        tapActivate()

        assertEquals(ACTIVE_1405, section)
    }

    @Test
    fun `TC-026 the activation carries only the identity of the shared client`() = antiTheftTest {
        inactive()
        api.activateAnswers += json(201, ACTIVE_BODY)

        tapActivate()

        val post = api.requests.lastOrNull()
        assertEquals(
            listOf("POST", IDENTITY_VALUE, null, null, 0L),
            listOf(
                post?.method,
                post?.getHeader(IDENTITY_HEADER),
                post?.getHeader("Authorization"),
                post?.getHeader("Cookie"),
                post?.bodySize,
            ),
        )
    }

    @Test
    fun `TC-027 an activation answered 200 shows the end time of that answer`() = antiTheftTest {
        inactive()
        api.activateAnswers += json(200, ACTIVE_BODY)

        tapActivate()

        assertEquals(ACTIVE_1405, section)
    }

    @Test
    fun `TC-028 taps and a foreground return during an activation send no second request`() = antiTheftTest {
        inactive()
        api.activateAnswers += json(201, ACTIVE_BODY)
        api.statusAnswers += json(200, ACTIVE_BODY)

        held(requests = 2) {
            antiTheft.activate()
            repeat(5) { antiTheft.activate() }
            antiTheft.refresh()
        }
        val during = api.requests.size
        release()

        assertEquals(Triple(2, 1, 1), Triple(during, api.count("POST"), api.count("GET")))
    }

    @Test
    fun `TC-028 retries during a held query send no second query`() = antiTheftTest {
        api.statusAnswers += json(200, INACTIVE_BODY)

        held {
            antiTheft.refresh()
            repeat(5) { antiTheft.refresh() }
            antiTheft.activate()
        }
        release()

        assertEquals(listOf("GET $STATUS_PATH"), api.methodsAndPaths)
    }

    @Test
    fun `TC-029 every activation failure shows the notice with inactive and the button`() {
        val failures = listOf(
            "dropped" to dropped(),
            "timeout" to noAnswer(),
            "401" to plain(401, ""),
            "500" to plain(500, ""),
            "503" to plain(503, "database unavailable\n"),
            "malformed" to json(201, "{not json"),
            "201 inactive" to json(201, INACTIVE_BODY),
        )

        val shown = failures.map { (name, answer) ->
            antiTheftTest(timeoutMs = 300) {
                inactive()
                api.activateAnswers += answer
                tapActivate()
                name to section
            }
        }

        assertEquals(failures.map { it.first to ACTIVATION_FAILED }, shown)
    }

    @Test
    fun `TC-029 a failed activation is never retried automatically`() {
        val failures = listOf(dropped(), noAnswer(), plain(401, ""), plain(500, ""), plain(503, ""), json(201, "x"))

        val posts = failures.map { answer ->
            antiTheftTest(timeoutMs = 300) {
                inactive()
                api.activateAnswers += answer
                tapActivate()
                api.activateAnswers += json(201, ACTIVE_BODY)
                advance(30 * 60 * 1000L)
                api.count("POST")
            }
        }

        assertEquals(List(failures.size) { 1 }, posts)
    }

    @Test
    fun `TC-030 tapping again after a failure activates and clears the notice`() = antiTheftTest {
        inactive()
        api.activateAnswers += plain(500, "")
        api.activateAnswers += json(201, ACTIVE_BODY)
        tapActivate()

        tapActivate()

        assertEquals(2 to ACTIVE_1405, api.count("POST") to section)
    }
}
