package com.jorge.locator.contacts

import kotlinx.coroutines.CompletableDeferred
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/** When a sync runs: start, change after 10 s of calm, 24 h after the last accepted one, one at a time (FR-010..014). */
class ContactTimingTest {
    @get:Rule
    val tmp = TemporaryFolder()

    @Test
    fun `TC-019 the service start sends one sync at once without any agenda change`() =
        contactTest(tmp.newFolder(), contact("Ana Ejemplo", "600 000 001")) {
            start()
            at(9 * SECOND)

            assertEquals(listOf(0L), sendTimes.toList())
        }

    @Test
    fun `TC-020 an added contact is sent 10 s after the change and not at 9 s`() =
        contactTest(tmp.newFolder(), contact("Ana Ejemplo", "600 000 001")) {
            source.contacts += contact("Beto Ejemplo", "600 000 002")
            changed()
            at(9 * SECOND)
            val at9 = syncBodies.size
            at(10 * SECOND)

            assertEquals(
                listOf<Any>(0, listOf(10 * SECOND), listOf("Ana Ejemplo" to "+34600000001", "Beto Ejemplo" to "+34600000002")),
                listOf(at9, sendTimes.toList(), lastEntries),
            )
        }

    @Test
    fun `TC-020 a changed contact is sent 10 s after the change`() =
        contactTest(tmp.newFolder(), contact("Ana Ejemplo", "600 000 001")) {
            source.contacts[0] = contact("Ana Cambiada", "600 000 001")
            changed()
            at(10 * SECOND)

            assertEquals(listOf(10 * SECOND) to listOf("Ana Cambiada" to "+34600000001"), sendTimes.toList() to lastEntries)
        }

    @Test
    fun `TC-020 a deleted contact is gone from the sync 10 s after the change`() =
        contactTest(tmp.newFolder(), contact("Ana Ejemplo", "600 000 001"), contact("Beto Ejemplo", "600 000 002")) {
            source.contacts.removeAt(1)
            changed()
            at(10 * SECOND)

            assertEquals(listOf(10 * SECOND) to listOf("Ana Ejemplo" to "+34600000001"), sendTimes.toList() to lastEntries)
        }

    @Test
    fun `TC-021 a burst of changes sends once, 10 s after the last, with the final agenda`() =
        contactTest(tmp.newFolder(), contact("Ana Ejemplo", "600 000 001"), contact("Beto Ejemplo", "600 000 002")) {
            changed()
            at(4 * SECOND)
            source.contacts += contact("Carla Ejemplo", "600 000 003")
            changed()
            at(8 * SECOND)
            source.contacts.removeAt(1)
            changed()
            at(17 * SECOND)
            val before = sendTimes.size
            at(18 * SECOND)

            assertEquals(
                listOf<Any>(0, listOf(18 * SECOND), listOf("Ana Ejemplo" to "+34600000001", "Carla Ejemplo" to "+34600000003")),
                listOf(before, sendTimes.toList(), lastEntries),
            )
        }

    @Test
    fun `TC-022 an accepted sync is followed by another exactly 24 h later without changes`() =
        contactTest(tmp.newFolder(), contact("Ana Ejemplo", "600 000 001")) {
            start()
            at(DAY - SECOND)
            val before = sendTimes.toList()
            at(DAY)

            assertEquals(listOf(listOf(0L), listOf(0L, DAY)), listOf(before, sendTimes.toList()))
        }

    @Test
    fun `TC-023 the 24 h count from the last accepted sync, not from a failed attempt`() =
        contactTest(tmp.newFolder(), contact("Ana Ejemplo", "600 000 001")) {
            api.syncAnswers += status(503)
            start()
            at(30 * SECOND + DAY - SECOND)
            val before = sendTimes.toList()
            at(30 * SECOND + DAY)

            assertEquals(
                listOf(listOf(0L, 30 * SECOND), listOf(0L, 30 * SECOND, 30 * SECOND + DAY)),
                listOf(before, sendTimes.toList()),
            )
        }

    @Test
    fun `TC-024 the next periodic time survives a restart`() =
        contactTest(tmp.newFolder(), contact("Ana Ejemplo", "600 000 001")) {
            start()
            at(10 * HOUR)
            recreate()
            revoke()
            start()
            grant()
            at(DAY - SECOND)
            val before = sendTimes.toList()
            at(DAY)

            assertEquals(listOf(listOf(0L), listOf(0L, DAY)), listOf(before, sendTimes.toList()))
        }

    @Test
    fun `TC-026 reasons during a sync in flight give exactly one more sync after it, never two at once`() =
        contactTest(tmp.newFolder(), contact("Ana Ejemplo", "600 000 001")) {
            val gate = CompletableDeferred<Unit>()
            holdNext = gate
            start()
            source.contacts += contact("Beto Ejemplo", "600 000 002")
            changed()
            at(2 * SECOND)
            source.contacts += contact("Carla Ejemplo", "600 000 003")
            changed()
            at(12 * SECOND)
            val whileHeld = syncBodies.size
            gate.complete(Unit)
            at(13 * SECOND)

            assertEquals(
                listOf<Any>(
                    0,
                    1,
                    2,
                    listOf("Ana Ejemplo" to "+34600000001", "Beto Ejemplo" to "+34600000002", "Carla Ejemplo" to "+34600000003"),
                ),
                listOf(whileHeld, maxInFlight, syncBodies.size, lastEntries),
            )
        }

    @Test
    fun `TC-027 a service start and the periodic time at the same instant never run two syncs at once`() =
        contactTest(tmp.newFolder(), contact("Ana Ejemplo", "600 000 001")) {
            start()
            at(DAY - SECOND)
            at(DAY)
            sync.serviceStarted()
            at(DAY)

            assertEquals(listOf(1, true), listOf(maxInFlight, sendTimes.size in 2..3))
        }
}
