package com.jorge.locator.contacts

import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/** The default region comes from the call policy, is kept, and defaults to ES (FR-LOCCONTACTS-009). */
class RegionTest {
    @get:Rule
    val tmp = TemporaryFolder()

    @Test
    fun `TC-012 national numbers are read in the region of the policy`() =
        contactTest(tmp.newFolder(), contact("Ana Ejemplo", "555 555 0101")) {
            api.policyAnswers += policyAnswer("US")
            start()

            assertEquals(listOf("Ana Ejemplo" to "+15555550101"), lastEntries)
        }

    @Test
    fun `TC-015 each sync asks the policy, then reads the agenda, then sends`() =
        contactTest(tmp.newFolder(), contact("Ana Ejemplo", "600 000 001")) {
            start()
            changed()
            at(10 * SECOND)

            assertEquals(listOf("policy", "read", "sync", "policy", "read", "sync"), events.toList())
        }

    @Test
    fun `TC-016 a policy that fails keeps the last region obtained`() =
        contactTest(tmp.newFolder(), contact("Ana Ejemplo", "555 555 0101")) {
            api.policyAnswers += policyAnswer("US")
            api.policyAnswers += status(503)
            start()
            changed()
            at(10 * SECOND)

            assertEquals(listOf(2, listOf("Ana Ejemplo" to "+15555550101")), listOf(syncBodies.size, lastEntries))
        }

    @Test
    fun `TC-017 without any region obtained numbers are read in ES and the sync is still sent`() {
        val failures = listOf(
            { r: ContactRig -> r.policyDown = true },
            { r: ContactRig -> r.api.policyAnswers += status(404) },
            { r: ContactRig -> r.api.policyAnswers += policyAnswer("ES").setBody("{not json") },
            { r: ContactRig -> r.api.policyAnswers += policyAnswer("es1") },
        )
        val results = failures.map { arrange ->
            var seen: List<Pair<String, String>> = emptyList()
            contactTest(tmp.newFolder(), contact("Ana Ejemplo", "600 000 001")) {
                arrange(this)
                start()
                seen = syncBodies.lastOrNull()?.let { entries(it) }.orEmpty()
            }
            seen
        }

        assertEquals(List(4) { listOf("Ana Ejemplo" to "+34600000001") }, results)
    }

    @Test
    fun `TC-018 the region obtained survives a restart`() =
        contactTest(tmp.newFolder(), contact("Ana Ejemplo", "555 555 0101")) {
            api.policyAnswers += policyAnswer("US")
            start()
            recreate()
            api.policyAnswers += status(503)
            start()

            assertEquals(listOf(2, listOf("Ana Ejemplo" to "+15555550101")), listOf(syncBodies.size, lastEntries))
        }
}
