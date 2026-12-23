package com.jorge.locator.contacts

import org.junit.Assert.assertEquals
import org.junit.Test

/** E.164 normalisation with the possible-length rule (FR-LOCCONTACTS-007, FR-LOCCONTACTS-008). */
class PhoneNumbersTest {
    @Test
    fun `TC-011 national, plus and 00 numbers with spaces and dashes are normalised in region ES`() {
        val results = listOf("600 000 001", "+1 555-555-0101", "0034 600 000 002").map { normalizeE164(it, "ES") }

        assertEquals(listOf("+34600000001", "+15555550101", "+34600000002"), results)
    }

    @Test
    fun `TC-013 every sent number has the E164 shape and a leading zero after plus is not sent`() {
        val photo = buildPhoto(
            listOf(RawContact("Ana Ejemplo", listOf("600 000 001", "+1 555-555-0101", "+0 600 000 001", "0034 600 000 002"))),
            "ES",
        )
        val shape = Regex("^\\+[1-9][0-9]{1,14}$")

        assertEquals(
            listOf("+15555550101", "+34600000001", "+34600000002") to true,
            photo.map { it.number }.sorted() to photo.all { shape.matches(it.number) },
        )
    }

    @Test
    fun `TC-014 an unassigned but possible number is sent`() {
        assertEquals("+15555550101", normalizeE164("+15555550101", "ES"))
    }

    @Test
    fun `TC-014 letters, too short, service codes and empty give no number and no error`() {
        val results = listOf("abc", "12", "*123#", "").map { runCatching { normalizeE164(it, "ES") }.getOrElse { it } }

        assertEquals(listOf<Any?>(null, null, null, null), results)
    }
}
