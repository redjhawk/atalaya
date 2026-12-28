package com.jorge.locator.alerts

import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File

/** Fake data only, and the `## Anti-theft alerts` section of the locator README (FR-ANTIALERT-010, 056, 069). */
class AlertDocsTest {
    /** Unit tests run from the app module directory. */
    private fun dir(relative: String): File =
        listOf(File(relative), File("apps/locator/app/$relative")).first { it.isDirectory }

    private val readme: String =
        listOf(File("../README.md"), File("apps/locator/README.md")).first { it.exists() }.readText()

    /** The text from the `## Anti-theft alerts` heading to the next second-level heading; empty when missing. */
    private val section: String = run {
        val lines = readme.lines()
        val start = lines.indexOfFirst { it.trim().equals("## Anti-theft alerts", ignoreCase = true) }
        if (start < 0) {
            ""
        } else {
            val rest = lines.drop(start + 1)
            val end = rest.indexOfFirst { it.startsWith("## ") }.let { if (it < 0) rest.size else it }
            rest.take(end).joinToString("\n")
        }
    }

    /** [section] lowercase with every run of whitespace as one space, so wrapped sentences match. */
    private val flat: String = section.lowercase().replace(Regex("\\s+"), " ")

    private val allowedNumbers = setOf("+34600000000", "+33600000000", "+34611111111")
    private val allowedCoordinates = setOf("40.00000", "-3.00000", "40.123456", "40.12346")

    private fun texts(): Map<String, String> {
        val sources = listOf(dir("src/main/java/com/jorge/locator/alerts"), dir("src/test/java/com/jorge/locator/alerts"))
            .flatMap { d -> d.walk().filter { it.extension == "kt" }.toList() }
            .associate { it.name to it.readText() }
        return sources + ("README.md#anti-theft-alerts" to section)
    }

    @Test
    fun `TC-072 the alerts sources, tests and README use only the example numbers`() {
        val found = texts().flatMap { (name, text) ->
            Regex("\\+[0-9]{8,15}").findAll(text).map { it.value }
                .filterNot { it in allowedNumbers }.map { "$name: $it" }.toList()
        }

        assertEquals(emptyList<String>(), found)
    }

    @Test
    fun `TC-072 the alerts sources, tests and README use only the fake coordinates`() {
        val found = texts().flatMap { (name, text) ->
            Regex("-?[0-9]{1,3}\\.[0-9]{4,}").findAll(text).map { it.value }
                .filterNot { it in allowedCoordinates }.map { "$name: $it" }.toList()
        }

        assertEquals(emptyList<String>(), found)
    }

    @Test
    fun `TC-073 the README section has the texts, the order, the 30 s hang-up and the offline behaviour`() {
        val required = listOf(
            "atalaya: modo antirrobo activado en",
            "atalaya: modo antirrobo renovado en",
            "atalaya: modo antirrobo desactivado en",
            "atalaya: modo antirrobo terminado en",
            "sin ubicación",
            "every sms first, then the calls",
            "hung up after 30 s",
            "only the latest event",
            "`not_sent_offline`",
            "end alert",
        )

        assertEquals(emptyList<String>(), required.filterNot { it in flat })
    }

    @Test
    fun `TC-073 the README section has the permissions with their grant commands and their limits`() {
        val required = listOf(
            "pm grant com.jorge.locator android.permission.send_sms",
            "pm grant com.jorge.locator android.permission.call_phone",
            "pm grant com.jorge.locator android.permission.answer_phone_calls",
            "the call policy does not cut the alert calls",
            "without `answer_phone_calls` the calls cannot be hung up",
            "`fr-fdn`",
            "manual checklist",
        )

        assertEquals(emptyList<String>(), required.filterNot { it in flat })
    }
}
