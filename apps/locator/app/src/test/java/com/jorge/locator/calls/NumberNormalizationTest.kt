package com.jorge.locator.calls

import com.jorge.locator.calls.CallMode.ALL_CONTACTS
import com.jorge.locator.calls.CallMode.EXPLICIT_LIST
import com.jorge.locator.calls.CallMode.OFF
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/**
 * National and international numbers normalized with the numbering plan of any region (FR-CALLSCREEN-026 to 030).
 * Fake example numbers only.
 */
class NumberNormalizationTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private fun rig(policy: CallPolicy) = CallsRig(tmp.newFolder(), policy)

    /** Verdicts of [dialled] outgoing and incoming, with [listed] in `EXPLICIT_LIST` and in the agenda (`ALL_CONTACTS`). */
    private fun fourWays(region: String, listed: String, dialled: String): List<CallVerdict> {
        val explicit = rig(policy(EXPLICIT_LIST, listed, region = region))
        val contacts = rig(policy(ALL_CONTACTS, region = region)).also { it.contacts.entries += listed }
        return listOf(explicit.out(dialled), explicit.inc(dialled), contacts.out(dialled), contacts.inc(dialled))
    }

    private val allA = List(4) { A }
    private val allB = List(4) { B }

    @Test
    fun `TC-101 international numbers with plus or 00 are allowed with region JP`() {
        val got = listOf(
            fourWays("JP", "+34600000001", "+34 600 00 00 01"),
            fourWays("JP", "+34600000001", "0034600000001"),
        )

        assertEquals(listOf(allA, allA), got)
    }

    @Test
    fun `TC-102 international numbers give the same verdict with any default region`() {
        val regions = listOf("JP", "ES", "FR", "GB", "US", "ZZ")
        val got = regions.map { region ->
            listOf(
                fourWays(region, "+34600000001", "+34600000001"),
                fourWays(region, "+34600000001", "0034600000001"),
                fourWays(region, "+34600000001", "+34600000002"),
            )
        }

        assertEquals(regions.map { listOf(allA, allA, allB) }, got)
    }

    @Test
    fun `TC-103 a national JP number dialled outgoing matches the listed number and a near miss is cut`() {
        val r = rig(policy(EXPLICIT_LIST, "+81312345678", region = "JP"))

        assertEquals(listOf(A, B), listOf(r.out("03-1234-5678"), r.out("03-1234-5679")))
    }

    @Test
    fun `TC-104 the same JP number written three ways rings incoming and a near miss is rejected`() {
        val r = rig(policy(EXPLICIT_LIST, "+81312345678", region = "JP"))

        assertEquals(
            listOf(A, A, A, B),
            listOf(r.inc("03-1234-5678"), r.inc("0312345678"), r.inc("+81 3 1234 5678"), r.inc("03-1234-5679")),
        )
    }

    @Test
    fun `TC-105 a national agenda number is read with the policy region JP`() {
        val r = rig(policy(ALL_CONTACTS, region = "JP"))
        r.contacts.entries += "03-1234-5678"

        assertEquals(
            listOf(A, A, B),
            listOf(r.inc("+81312345678"), r.out("03-1234-5678"), r.out("03-1234-5679")),
        )
    }

    private data class Row(val region: String, val listed: String, val dialled: String, val expected: CallVerdict)

    @Test
    fun `TC-106 national numbers of DE AU and BR match with trunk prefix and area code punctuation`() {
        val rows = listOf(
            Row("DE", "+4930123456", "030 123456", A),
            Row("DE", "+4930123456", "030 123457", B),
            Row("AU", "+61212345678", "(02) 1234 5678", A),
            Row("AU", "+61212345678", "(02) 1234 5679", B),
            Row("BR", "+551123456789", "(11) 2345-6789", A),
            Row("BR", "+551123456789", "(11) 2345-6780", B),
        )

        val got = rows.map { fourWays(it.region, it.listed, it.dialled) }

        assertEquals(rows.map { row -> List(4) { row.expected } }, got)
    }

    @Test
    fun `TC-107 GB numbers of two national lengths match with and without the trunk 0`() {
        val got = listOf(
            fourWays("GB", "+441632960001", "01632 960 001"),
            fourWays("GB", "+441632960001", "1632 960 001"),
            fourWays("GB", "+44169770123", "016977 0123"),
            fourWays("GB", "+44169770123", "16977 0123"),
        )

        assertEquals(List(4) { allA }, got)
    }

    @Test
    fun `TC-108 a variable length GB agenda number matches the international call and a near miss is rejected`() {
        val r = rig(policy(ALL_CONTACTS, region = "GB"))
        r.contacts.entries += "016977 0123"

        assertEquals(listOf(A, B), listOf(r.inc("+44169770123"), r.inc("+44169770124")))
    }

    @Test
    fun `TC-109 the trunk 0 is optional in FR and a near miss is blocked`() {
        val got = listOf(
            fourWays("FR", "+33612345678", "06 12 34 56 78"),
            fourWays("FR", "+33612345678", "6 12 34 56 78"),
            fourWays("FR", "+33612345678", "06 12 34 56 79"),
        )

        assertEquals(listOf(allA, allA, allB), got)
    }

    @Test
    fun `TC-110 a number of impossible length in ES is blocked although its digits equal the listed national part`() {
        assertEquals(allB, fourWays("ES", "+34600000", "600 00 00"))
    }

    @Test
    fun `TC-110 an impossible ES agenda entry with the same digits does not allow the call`() {
        val r = rig(policy(ALL_CONTACTS, region = "ES"))
        r.contacts.entries += "600 00 00"

        assertEquals(listOf(B, B), listOf(r.out("600 00 00"), r.inc("600 00 00")))
    }

    @Test
    fun `TC-111 too long and too short ES numbers are blocked and the valid control is allowed`() {
        val got = listOf(
            fourWays("ES", "+34600000001", "600 00 00 01 23"),
            fourWays("ES", "+34600000001", "6000"),
            fourWays("ES", "+34600000001", "600 00 00 01"),
        )

        assertEquals(listOf(allB, allB, allA), got)
    }

    @Test
    fun `TC-112 an unnormalizable number is blocked only while the restriction is active`() {
        val restricted = rig(policy(EXPLICIT_LIST, "+34600000001", region = "ES"))
        val off = rig(policy(OFF, region = "ES"))

        assertEquals(
            listOf(B, B, A, A),
            listOf(restricted.out("600 00 00"), restricted.inc("600 00 00"), off.out("600 00 00"), off.inc("600 00 00")),
        )
    }

    @Test
    fun `TC-113 with region ZZ national numbers are blocked even when the digits match a listed national part`() {
        val got = listOf(
            fourWays("ZZ", "+34600000001", "600 00 00 01"),
            fourWays("ZZ", "+34600000001", "0600000001"),
        )

        assertEquals(listOf(allB, allB), got)
    }

    @Test
    fun `TC-114 international numbers still work with region ZZ`() {
        val r = rig(policy(EXPLICIT_LIST, "+34600000001", region = "ZZ"))

        assertEquals(listOf(A, A), listOf(r.out("+34 600 00 00 01"), r.inc("0034600000001")))
    }

    @Test
    fun `TC-115 an unnormalizable agenda entry is ignored and allows nothing`() {
        val r = rig(policy(ALL_CONTACTS, region = "ES"))
        r.contacts.entries += listOf("600 00 00", "600 00 00 01")

        assertEquals(listOf(A, B), listOf(r.inc("+34600000001"), r.inc("600 00 00")))
    }

    @Test
    fun `TC-116 garbage and empty dialled numbers are blocked without an exception`() {
        val inputs = listOf("", "abc", "+", "00", "++34600000001")

        val got = inputs.map { fourWays("ES", "+34600000001", it) }

        assertEquals(inputs.map { allB }, got)
    }

    @Test
    fun `TC-117 a malformed region never throws nor allows a national number while international numbers still match`() {
        val regions = listOf("jp", "", "JPN")

        // The store refuses such a region on load, so the policy reaches the screener in memory.
        val got = regions.map { region ->
            val explicit = rig(policy(EXPLICIT_LIST, "+81312345678", region = "ES"))
            explicit.screener.replacePolicy(policy(EXPLICIT_LIST, "+81312345678", region = region))
            val contacts = rig(policy(ALL_CONTACTS, region = "ES")).also { it.contacts.entries += "+81312345678" }
            contacts.screener.replacePolicy(policy(ALL_CONTACTS, region = region))
            listOf("03-1234-5678", "+81 3 1234 5678").flatMap { dialled ->
                listOf(explicit.out(dialled), explicit.inc(dialled), contacts.out(dialled), contacts.inc(dialled))
            }
        }

        assertEquals(regions.map { allB + allA }, got)
    }

    @Test
    fun `TC-118 an unassigned US 555 number still normalizes and a near miss is blocked`() {
        val got = listOf(
            fourWays("US", "+15555550101", "(555) 555-0101"),
            fourWays("US", "+15555550101", "555-0102"),
        )

        assertEquals(listOf(allA, allB), got)
    }

    // Regression rows of RegionTest TC-011, TC-012 and TC-013 (#133), rerun under #197.
    @Test
    fun `TC-119 the literal rows of RegionTest TC-011, TC-012 and TC-013 keep their verdicts`() {
        val rows = listOf(
            Row("ES", "+34600000001", "600 00 00 01", A),
            Row("FR", "+34600000001", "600 00 00 01", B),
            Row("ES", "+34600000001", "+34 600 00 00 01", A),
            Row("ES", "+34600000001", "0034600000001", A),
            Row("ES", "+34600000001", "+1 555 555 0101", B),
            Row("FR", "+33612345678", "06 12 34 56 78", A),
        )

        val got = rows.map { fourWays(it.region, it.listed, it.dialled) }

        assertEquals(rows.map { row -> List(4) { row.expected } }, got)
    }
}
