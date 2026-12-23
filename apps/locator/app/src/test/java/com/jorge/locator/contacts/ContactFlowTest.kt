package com.jorge.locator.contacts

import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/** Whole flows over real HTTP: new contact, no network, periodic (FR-LOCCONTACTS-001, 009..017). */
class ContactFlowTest {
    @get:Rule
    val tmp = TemporaryFolder()

    @Test
    fun `TC-046 a new contact is sent 10 s later with the whole agenda after the policy request`() =
        contactTest(tmp.newFolder(), contact("Beto Ejemplo", "600 000 002")) {
            api.policyAnswers += policyAnswer("ES")
            start()
            at(SECOND)
            val seen = api.requests.size
            api.policyAnswers += policyAnswer("ES")
            source.contacts += contact("Ana Ejemplo", "600 000 001", "+1 555-555-0101")
            changed()
            at(11 * SECOND)

            assertEquals(
                listOf(
                    listOf("GET $POLICY_PATH", "POST $SYNC_PATH"),
                    listOf(0L, 11 * SECOND),
                    listOf(
                        "Ana Ejemplo" to "+15555550101",
                        "Ana Ejemplo" to "+34600000001",
                        "Beto Ejemplo" to "+34600000002",
                    ),
                ),
                listOf(api.requests.drop(seen), sendTimes.toList(), lastEntries),
            )
        }

    @Test
    fun `TC-047 a contact deleted without network is sent as soon as the network returns`() =
        contactTest(tmp.newFolder(), contact("Ana Ejemplo", "600 000 001"), contact("Beto Ejemplo", "600 000 002")) {
            start()
            offline = true
            at(100 * SECOND)
            source.contacts.removeAt(1)
            changed()
            at(249 * SECOND)
            offline = false
            networkBack()
            val delivered = lastEntries
            val accepted = syncBodies.size
            offline = true
            changed()
            at(340 * SECOND)

            assertEquals(
                listOf(
                    listOf(0L, 110, 140, 200, 249, 259, 289).map { it * SECOND },
                    listOf("Ana Ejemplo" to "+34600000001"),
                    2,
                ),
                listOf(sendTimes.toList(), delivered, accepted),
            )
        }

    @Test
    fun `TC-048 without changes the same agenda is sent at start and every 24 h`() =
        contactTest(tmp.newFolder(), contact("Ana Ejemplo", "600 000 001")) {
            start()
            at(2 * DAY)

            assertEquals(
                listOf(listOf(0L, DAY, 2 * DAY), true),
                listOf(sendTimes.toList(), syncBodies.size == 3 && syncBodies.distinct().size == 1),
            )
        }
}
