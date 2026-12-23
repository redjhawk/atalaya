package com.jorge.locator.calls

import com.jorge.locator.calls.CallMode.ALL_CONTACTS
import com.jorge.locator.calls.CallMode.EXPLICIT_LIST
import com.jorge.locator.calls.CallMode.OFF
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/** The all-contacts mode and the contacts permission (FR-CALLSCREEN-005, 006, 021, 022). */
class ContactsDecisionTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private fun rig(policy: CallPolicy, vararg agenda: String) =
        CallsRig(tmp.newFolder(), policy).also { it.contacts.entries += agenda }

    @Test
    fun `TC-007 every number of a contact is allowed whatever its format`() {
        val r = rig(policy(ALL_CONTACTS), "600 00 00 01", "+34 910 00 00 02")

        assertEquals(
            List(3) { A },
            listOf(r.inc("+34910000002"), r.inc("+34600000001"), r.out("910 00 00 02")),
        )
    }

    @Test
    fun `TC-008 an agenda number that cannot be normalized allows nothing and does not break the others`() {
        val r = rig(policy(ALL_CONTACTS), "+34600000001", "not-a-number", "abc")

        assertEquals(listOf(B, B, A), listOf(r.out("abc"), r.out("not-a-number"), r.out("+34600000001")))
    }

    @Test
    fun `TC-009 a contact added or deleted counts from the next call`() {
        val r = rig(policy(ALL_CONTACTS))

        val before = r.out("+34600000003")
        r.contacts.entries += "+34600000003"
        val added = r.out("+34600000003")
        r.contacts.entries -= "+34600000003"
        val deleted = r.out("+34600000003")

        assertEquals(listOf(B, A, B), listOf(before, added, deleted))
    }

    @Test
    fun `TC-041 without the contacts permission all contacts blocks and does not read the agenda`() {
        val r = rig(policy(ALL_CONTACTS), "+34600000001")
        r.contacts.readable = false

        val verdicts = listOf(r.out("+34600000001"), r.inc("+34600000001"))

        assertEquals(listOf(B, B) to 0, verdicts to r.contacts.reads.get())
    }

    @Test
    fun `TC-042 without the contacts permission the explicit list and OFF decide as usual`() {
        val explicit = rig(policy(EXPLICIT_LIST, "+34600000001")).also { it.contacts.readable = false }
        val off = rig(policy(OFF)).also { it.contacts.readable = false }

        assertEquals(
            listOf(A, B, A, A, A, A),
            listOf(
                explicit.out("600 00 00 01"),
                explicit.out("600 00 00 02"),
                off.out("+34600000009"),
                off.out("600 00 00 09"),
                off.inc("+34600000009"),
                off.inc(null),
            ),
        )
    }

    @Test
    fun `TC-043 granting the contacts permission later allows the next call without a restart`() {
        val r = rig(policy(ALL_CONTACTS), "+34600000001")
        r.contacts.readable = false

        val before = r.out("+34600000001")
        r.contacts.readable = true
        val after = r.out("+34600000001")

        assertEquals(listOf(B, A), listOf(before, after))
    }
}
