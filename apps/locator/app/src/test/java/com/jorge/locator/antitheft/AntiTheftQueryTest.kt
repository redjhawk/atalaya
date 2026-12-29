package com.jorge.locator.antitheft

import com.jorge.locator.status.AntiTheftView
import org.junit.Assert.assertEquals
import org.junit.Test

class AntiTheftQueryTest {
    @Test
    fun `TC-019 opening sends one status query and shows consulting without a button meanwhile`() = antiTheftTest {
        api.statusAnswers += json(200, INACTIVE_BODY)

        held { antiTheft.refresh() }
        val meanwhile = section
        release()

        assertEquals(listOf("GET $STATUS_PATH") to CONSULTING, api.methodsAndPaths to meanwhile)
    }

    @Test
    fun `TC-019 before the answer no active or inactive state is shown`() = antiTheftTest {
        api.statusAnswers += json(200, INACTIVE_BODY)

        held { antiTheft.refresh() }
        val before = seen.toList()
        release()

        assertEquals(listOf<AntiTheftView>(AntiTheftView.Consulting), before)
    }

    @Test
    fun `TC-020 every return to foreground queries again and nothing is activated`() = antiTheftTest {
        repeat(3) { api.statusAnswers += json(200, INACTIVE_BODY) }
        open()

        foreground()
        foreground()

        assertEquals(3 to 0, api.count("GET") to api.count("POST"))
    }

    @Test
    fun `TC-021 an active answer shows the end time and no button`() = antiTheftTest {
        api.statusAnswers += json(200, ACTIVE_BODY)

        open()

        assertEquals(ACTIVE_1405, section)
    }

    @Test
    fun `TC-023 an inactive answer shows inactive with the activate button and sends no activation`() =
        antiTheftTest {
            api.statusAnswers += json(200, INACTIVE_BODY)

            open()

            assertEquals(INACTIVE to 0, section to api.count("POST"))
        }

    @Test
    fun `TC-024 every query failure shows could not query with retry and no activation`() {
        val failures = listOf(
            "refused" to null,
            "timeout" to noAnswer(),
            "401" to plain(401, ""),
            "500" to plain(500, ""),
            "503" to plain(503, "database unavailable\n"),
            "malformed" to json(200, "{not json"),
            "missing active" to json(200, """{"ends_at":null}"""),
            "active without end" to json(200, """{"active":true,"ends_at":null}"""),
            "inactive with end" to json(200, """{"active":false,"ends_at":1893499500000}"""),
            "empty body" to json(200, ""),
        )

        val shown = failures.map { (name, answer) ->
            antiTheftTest(timeoutMs = 300) {
                if (answer == null) refuse() else api.statusAnswers += answer
                open()
                name to (section to api.count("POST"))
            }
        }

        assertEquals(failures.map { it.first to (QUERY_FAILED to 0) }, shown)
    }

    @Test
    fun `TC-025 retry repeats the query showing consulting then inactive`() = antiTheftTest {
        api.statusAnswers += plain(500, "")
        api.statusAnswers += json(200, INACTIVE_BODY)
        open()
        seen.clear()

        tapRetry()

        assertEquals(
            Triple(2, 0, listOf(AntiTheftView.Consulting, AntiTheftView.Inactive())),
            Triple(api.count("GET"), api.count("POST"), seen.toList()),
        )
    }

    @Test
    fun `TC-025 after retry the section shows inactive with the activate button`() = antiTheftTest {
        api.statusAnswers += plain(500, "")
        api.statusAnswers += json(200, INACTIVE_BODY)
        open()

        tapRetry()

        assertEquals(INACTIVE, section)
    }

    @Test
    fun `TC-031 a failed re-query replaces the old active state`() = antiTheftTest {
        api.statusAnswers += json(200, ACTIVE_BODY)
        api.statusAnswers += plain(503, "database unavailable\n")
        open()

        foreground()

        assertEquals(QUERY_FAILED, section)
    }

    @Test
    fun `TC-034 time passing in the foreground sends nothing and keeps the shown end time`() = antiTheftTest {
        api.statusAnswers += json(200, ACTIVE_BODY)
        open()

        advance(3 * 60 * 60 * 1000L)

        assertEquals(1 to ACTIVE_1405, api.requests.size to section)
    }
}
