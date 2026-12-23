package com.jorge.locator.contacts

import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/** Without READ_CONTACTS nothing is read or sent; an empty agenda is an empty list (FR-018, FR-019). */
class ContactPermissionTest {
    @get:Rule
    val tmp = TemporaryFolder()

    @Test
    fun `TC-034 without permission no trigger reads the agenda or sends a sync`() =
        contactTest(tmp.newFolder(), contact("Ana Ejemplo", "600 000 001"), granted = false) {
            start()
            changed()
            at(10 * SECOND)
            networkBack()
            at(DAY + 2 * HOUR)
            networkBack()

            assertEquals(
                listOf<Any>(0, 0),
                listOf(source.reads, api.requests.count { it == "POST $SYNC_PATH" }),
            )
        }

    @Test
    fun `TC-035 a permission granted later is used at the next reason only`() =
        contactTest(tmp.newFolder(), contact("Ana Ejemplo", "600 000 001"), granted = false) {
            start()
            at(HOUR)
            grant()
            at(2 * HOUR)
            val before = sendTimes.toList()
            changed()
            at(2 * HOUR + 10 * SECOND)

            assertEquals(listOf(emptyList(), listOf(2 * HOUR + 10 * SECOND)), listOf(before, sendTimes.toList()))
        }

    @Test
    fun `TC-036 a permission revoked during a retry wait stops the retry`() =
        contactTest(tmp.newFolder(), contact("Ana Ejemplo", "600 000 001")) {
            api.syncAnswers += status(503)
            start()
            at(10 * SECOND)
            revoke()
            at(2 * HOUR)

            assertEquals(listOf(1, 1), listOf(source.reads, api.requests.count { it == "POST $SYNC_PATH" }))
        }

    @Test
    fun `TC-037 an empty agenda sends an empty list`() =
        contactTest(tmp.newFolder()) {
            start()

            assertEquals(listOf("""{"contacts":[]}"""), syncBodies)
        }

    @Test
    fun `TC-037 an agenda with only invalid numbers sends an empty list`() =
        contactTest(tmp.newFolder(), contact("Beto Ejemplo", "abc"), contact("Carla Ejemplo")) {
            start()

            assertEquals(listOf("""{"contacts":[]}"""), syncBodies)
        }
}
