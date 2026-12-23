package com.jorge.locator.contacts

import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File

/** The contacts sync section of the locator README (FR-LOCCONTACTS-024). */
class ContactDocsTest {
    /** Unit tests run from the app module directory. */
    private val readme: String =
        listOf(File("../README.md"), File("apps/locator/README.md")).first { it.exists() }.readText()

    /** The text from the `## Contact sync` heading to the next second-level heading, lowercase; empty when missing. */
    private val section: String = run {
        val lines = readme.lines()
        val start = lines.indexOfFirst { it.trim().equals("## Contact sync", ignoreCase = true) }
        if (start < 0) {
            ""
        } else {
            val rest = lines.drop(start + 1)
            val end = rest.indexOfFirst { it.startsWith("## ") }.let { if (it < 0) rest.size else it }
            rest.take(end).joinToString("\n").lowercase()
        }
    }

    private fun missing(vararg required: String): List<String> = required.filterNot { it in section }

    @Test
    fun `TC-045 the README contact sync section says only name and number are sent`() {
        assertEquals(emptyList<String>(), missing("name and number only"))
    }

    @Test
    fun `TC-045 the README contact sync section explains E164 and the policy default region`() {
        assertEquals(emptyList<String>(), missing("e.164", "default region", "call policy"))
    }

    @Test
    fun `TC-045 the README contact sync section lists the three triggers`() {
        assertEquals(emptyList<String>(), missing("service start", "10 s", "24 hours"))
    }

    @Test
    fun `TC-045 the README contact sync section describes the retry`() {
        assertEquals(emptyList<String>(), missing("30 s", "30 min"))
    }

    @Test
    fun `TC-045 the README contact sync section describes the behaviour without permission`() {
        assertEquals(emptyList<String>(), missing("without `read_contacts`"))
    }

    @Test
    fun `TC-045 the README contact sync section has the root command granting READ_CONTACTS`() {
        assertEquals(emptyList<String>(), missing("pm grant com.jorge.locator android.permission.read_contacts"))
    }

    @Test
    fun `TC-045 the README contact sync section has the three manual checklist items`() {
        assertEquals(
            emptyList<String>(),
            missing("contact with two numbers", "deleted contact disappears", "change without network"),
        )
    }

    @Test
    fun `TC-045 the README contact sync section uses only obviously fake example numbers`() {
        val numbers = Regex("\\+?[0-9][0-9 -]{7,}[0-9]").findAll(section).map { it.value.filter(Char::isDigit) }.toList()
        val fake = Regex("(34)?6000000[0-9]{2}|1?555555[0-9]{4}")

        assertEquals(emptyList<String>(), numbers.filterNot { fake.matches(it) })
    }
}
