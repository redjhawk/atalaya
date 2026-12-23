package com.jorge.locator.contacts

import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/** What a sync sends: name and number only, normalised, named, deduplicated, ordered and capped (FR-LOCCONTACTS-001..006). */
class ContactPhotoTest {
    @get:Rule
    val tmp = TemporaryFolder()

    @Test
    fun `TC-001 the sync body has only contacts with name and number and none of the extra fields`() {
        val ana = contact("Ana Ejemplo", "600 000 001")
        val beto = contact("Beto Ejemplo", "600 000 002")
        contactTest(tmp.newFolder(), ana, beto) {
            start()
            val body = syncBodies.singleOrNull() ?: """{"missing":[]}"""
            val extras = listOf(ana.email, ana.notes, ana.photo, ana.address).filter { it in body }

            assertEquals(
                listOf(setOf("contacts"), List(2) { setOf("name", "number") }, emptyList<String>(), listOf(SYNC_PATH)),
                listOf(topKeys(body), entryKeys(body), extras, api.requests.filter { it.startsWith("POST") }.map { it.removePrefix("POST ") }),
            )
        }
    }

    @Test
    fun `TC-002 a contact with two numbers is sent as two entries with the same name`() =
        contactTest(tmp.newFolder(), contact("Ana Ejemplo", "600 000 001", "+1 555-555-0101")) {
            start()

            assertEquals(
                listOf("Ana Ejemplo" to "+15555550101", "Ana Ejemplo" to "+34600000001"),
                lastEntries.sortedBy { it.second },
            )
        }

    @Test
    fun `TC-003 contacts without valid numbers are left out and do not block the valid one`() =
        contactTest(
            tmp.newFolder(),
            contact("Beto Ejemplo"),
            contact("Carla Ejemplo", "abc", "12", "*123#"),
            contact("Dani Ejemplo", "600 000 003"),
        ) {
            start()

            assertEquals(listOf("Dani Ejemplo" to "+34600000003"), lastEntries)
        }

    @Test
    fun `TC-004 an invalid number of a contact is dropped and its valid numbers are sent`() =
        contactTest(tmp.newFolder(), contact("Ana Ejemplo", "600 000 001", "abc", "+1 555-555-0101")) {
            start()

            assertEquals(
                listOf("Ana Ejemplo" to "+15555550101", "Ana Ejemplo" to "+34600000001"),
                lastEntries.sortedBy { it.second },
            )
        }

    @Test
    fun `TC-005 names are trimmed and an empty, blank or absent name becomes the entry's number`() {
        val photo = buildPhoto(
            listOf(
                RawContact("  Ana Ejemplo  ", listOf("600 000 010")),
                RawContact("", listOf("600 000 011")),
                RawContact("   ", listOf("600 000 012")),
                RawContact(null, listOf("600 000 013")),
            ),
            "ES",
        )

        assertEquals(
            setOf(
                Entry("Ana Ejemplo", "+34600000010"),
                Entry("+34600000011", "+34600000011"),
                Entry("+34600000012", "+34600000012"),
                Entry("+34600000013", "+34600000013"),
            ),
            photo.toSet(),
        )
    }

    @Test
    fun `TC-006 a name longer than 100 characters is cut to 100 and one of exactly 100 is kept`() {
        val long = "a".repeat(150)
        val exact = "b".repeat(100)

        val photo = buildPhoto(
            listOf(RawContact(long, listOf("600 000 014")), RawContact(exact, listOf("600 000 015"))),
            "ES",
        )

        assertEquals(
            setOf(Entry("a".repeat(100), "+34600000014"), Entry(exact, "+34600000015")),
            photo.toSet(),
        )
    }

    @Test
    fun `TC-007 a contact without name and two numbers names each entry with its own number`() {
        val photo = buildPhoto(listOf(RawContact(null, listOf("600 000 021", "600 000 022"))), "ES")

        assertEquals(
            setOf(Entry("+34600000021", "+34600000021"), Entry("+34600000022", "+34600000022")),
            photo.toSet(),
        )
    }

    @Test
    fun `TC-008 a repeated name and number is sent once and the same number under another name is kept`() =
        contactTest(
            tmp.newFolder(),
            contact("Ana Ejemplo", "600 000 001"),
            contact("Ana Ejemplo", "+34 600 000 001"),
            contact("Ana Ejemplo", "600 000 001", "600 000 001"),
            contact("Ana E.", "600 000 001"),
        ) {
            start()

            assertEquals(
                listOf("Ana E." to "+34600000001", "Ana Ejemplo" to "+34600000001"),
                lastEntries,
            )
        }

    @Test
    fun `TC-009 entries are ordered by name and then by number`() {
        val photo = buildPhoto(
            listOf(
                RawContact("Zoe", listOf("+34600000030")),
                RawContact("Ana", listOf("+34600000032")),
                RawContact("Ana", listOf("+34600000031")),
                RawContact("Beto", listOf("+34600000033")),
            ),
            "ES",
        )

        assertEquals(
            listOf(
                Entry("Ana", "+34600000031"),
                Entry("Ana", "+34600000032"),
                Entry("Beto", "+34600000033"),
                Entry("Zoe", "+34600000030"),
            ),
            photo,
        )
    }

    private fun many(count: Int): Array<FakeContact> =
        Array(count) { i -> contact("c%04d".format(i + 1), "+34%09d".format(600_100_000 + i + 1)) }

    @Test
    fun `TC-010 of 5001 contacts the first 5000 in order are sent`() =
        contactTest(tmp.newFolder(), *many(5001)) {
            start()
            val names = lastEntries.map { it.first }

            assertEquals(
                listOf<Any>(5000, "c0001", "c5000", false),
                listOf(names.size, names.firstOrNull(), names.lastOrNull(), "c5001" in names),
            )
        }

    @Test
    fun `TC-010 exactly 5000 contacts are all sent`() =
        contactTest(tmp.newFolder(), *many(5000)) {
            start()

            assertEquals(5000, lastEntries.size)
        }
}
