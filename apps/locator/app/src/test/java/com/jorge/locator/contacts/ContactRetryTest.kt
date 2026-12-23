package com.jorge.locator.contacts

import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/** Retries: fresh read, 30 s doubling to 30 min, reset on success, early on network, superseded by a change (FR-013, 015..017). */
class ContactRetryTest {
    @get:Rule
    val tmp = TemporaryFolder()

    @Test
    fun `TC-025 a retry reads the agenda again and sends it as it is now`() =
        contactTest(tmp.newFolder(), contact("Ana Ejemplo", "600 000 001")) {
            api.syncAnswers += status(503)
            start()
            source.contacts[0] = contact("Ana Nueva", "600 000 001")
            at(30 * SECOND)

            assertEquals(
                listOf<Any>(2, listOf("Ana Nueva" to "+34600000001"), false),
                listOf(source.reads, lastEntries, "Ana Ejemplo" in syncBodies.lastOrNull().orEmpty()),
            )
        }

    @Test
    fun `TC-028 failures are retried after 30 s doubling up to 30 min`() =
        contactTest(tmp.newFolder(), contact("Ana Ejemplo", "600 000 001")) {
            repeat(20) { api.syncAnswers += status(503) }
            start()
            at(7290 * SECOND)

            assertEquals(
                listOf(0L, 30, 90, 210, 450, 930, 1890, 3690, 5490, 7290).map { it * SECOND },
                sendTimes.toList(),
            )
        }

    @Test
    fun `TC-029 refused, no response, 503, 404 and 500 are failures and only 200 is a success`() =
        contactTest(tmp.newFolder(), contact("Ana Ejemplo", "600 000 001")) {
            script += Answer.Refused
            script += Answer.NoResponse
            script += Answer.Status(503)
            script += Answer.Status(404)
            script += Answer.Status(500)
            start()
            at(930 * SECOND + HOUR)

            assertEquals(listOf(0L, 30, 90, 210, 450, 930).map { it * SECOND }, sendTimes.toList())
        }

    @Test
    fun `TC-030 after an accepted sync the next failure waits 30 s again`() =
        contactTest(tmp.newFolder(), contact("Ana Ejemplo", "600 000 001")) {
            api.syncAnswers += status(503)
            api.syncAnswers += status(503)
            start()
            at(100 * SECOND)
            api.syncAnswers += status(503)
            changed()
            at(200 * SECOND)

            assertEquals(listOf(0L, 30, 90, 110, 140).map { it * SECOND }, sendTimes.toList())
        }

    @Test
    fun `TC-031 the network coming back sends a pending retry at once`() =
        contactTest(tmp.newFolder(), contact("Ana Ejemplo", "600 000 001")) {
            api.syncAnswers += status(503)
            start()
            at(20 * SECOND)
            networkBack()

            assertEquals(listOf(0L, 20 * SECOND), sendTimes.toList())
        }

    @Test
    fun `TC-031 the network coming back during a long wait sends at once`() =
        contactTest(tmp.newFolder(), contact("Ana Ejemplo", "600 000 001")) {
            repeat(6) { api.syncAnswers += status(503) }
            start()
            at(1000 * SECOND)
            networkBack()

            assertEquals(listOf(0L, 30, 90, 210, 450, 930, 1000).map { it * SECOND }, sendTimes.toList())
        }

    @Test
    fun `TC-031 the network coming back without a pending retry sends nothing`() =
        contactTest(tmp.newFolder(), contact("Ana Ejemplo", "600 000 001")) {
            start()
            at(20 * SECOND)
            networkBack()
            at(HOUR)

            assertEquals(listOf(0L), sendTimes.toList())
        }

    @Test
    fun `TC-032 an agenda change replaces a pending retry and sends once 10 s later`() =
        contactTest(tmp.newFolder(), contact("Ana Ejemplo", "600 000 001")) {
            repeat(3) { api.syncAnswers += status(503) }
            start()
            at(100 * SECOND)
            source.contacts += contact("Beto Ejemplo", "600 000 002")
            changed()
            at(300 * SECOND)

            assertEquals(
                listOf(0L, 30, 90, 110).map { it * SECOND } to
                    listOf("Ana Ejemplo" to "+34600000001", "Beto Ejemplo" to "+34600000002"),
                sendTimes.toList() to lastEntries,
            )
        }

    @Test
    fun `TC-033 a device not enrolled is retried on the same schedule`() =
        contactTest(tmp.newFolder(), contact("Ana Ejemplo", "600 000 001")) {
            api.syncAnswers += status(403)
            api.syncAnswers += status(404)
            api.syncAnswers += status(403)
            start()
            at(210 * SECOND)

            assertEquals(listOf(0L, 30, 90, 210).map { it * SECOND }, sendTimes.toList())
        }
}
