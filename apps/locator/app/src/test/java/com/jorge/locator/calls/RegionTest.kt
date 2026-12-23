package com.jorge.locator.calls

import com.jorge.locator.calls.CallMode.ALL_CONTACTS
import com.jorge.locator.calls.CallMode.EXPLICIT_LIST
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/** Numbers compared in E.164 with the policy's default region (FR-CALLSCREEN-008). */
class RegionTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private fun rig(policy: CallPolicy) = CallsRig(tmp.newFolder(), policy)

    @Test
    fun `TC-011 the same dialled digits are allowed with ES and blocked with FR`() {
        val es = rig(policy(EXPLICIT_LIST, "+34600000001", region = "ES"))
        val fr = rig(policy(EXPLICIT_LIST, "+34600000001", region = "FR"))

        assertEquals(listOf(A, B), listOf(es.out("600 00 00 01"), fr.out("600 00 00 01")))
    }

    private data class Row(val region: String, val listed: String, val dialled: String, val expected: CallVerdict)

    @Test
    fun `TC-012 formats with and without prefix and other countries give the expected verdict both ways`() {
        val rows = listOf(
            Row("ES", "+34600000001", "+34 600 00 00 01", A),
            Row("ES", "+34600000001", "0034600000001", A),
            Row("US", "+15555550101", "(555) 555-0101", A),
            Row("US", "+15555550101", "555-0102", B),
            Row("ES", "+34600000001", "+1 555 555 0101", B),
            Row("FR", "+33612345678", "06 12 34 56 78", A),
        )
        val got = rows.map { row ->
            val explicit = rig(policy(EXPLICIT_LIST, row.listed, region = row.region))
            val contacts = rig(policy(ALL_CONTACTS, region = row.region)).also { it.contacts.entries += row.listed }
            listOf(explicit.out(row.dialled), explicit.inc(row.dialled), contacts.out(row.dialled), contacts.inc(row.dialled))
        }

        assertEquals(rows.map { row -> List(4) { row.expected } }, got)
    }

    @Test
    fun `TC-013 agenda and call are normalized with the same policy region`() {
        val r = rig(policy(ALL_CONTACTS, region = "ES"))
        r.contacts.entries += "600 00 00 01"

        val withEs = r.out("600 00 00 01")
        r.screener.replacePolicy(policy(ALL_CONTACTS, region = "FR"))
        val withFr = r.out("600 00 00 01")
        val spanishNumberWithFr = r.out("+34600000001")

        assertEquals(listOf(A, A, B), listOf(withEs, withFr, spanishNumberWithFr))
    }
}
