package com.jorge.locator.antitheft

import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File

/** Checks on the test sources of #146 themselves (FR-ATTRACK-019, -020). */
class AntiTheftSuiteTest {
    /** The sources of this package; unit tests run from the app module directory. */
    private val sources: List<File> =
        listOf(
            File("src/test/java/com/jorge/locator/antitheft"),
            File("apps/locator/app/src/test/java/com/jorge/locator/antitheft"),
        ).first { it.isDirectory }.walk()
            .filter { it.isFile && it.name.endsWith(".kt") && it.name !in ANTI_THEFT_BUTTON_FILES }
            .toList()

    private val text: Map<String, String> = sources.associate { it.name to it.readText() }

    @Test
    fun `TC-070 the anti-theft tests never sleep nor read the system clock`() {
        val forbidden = listOf("Thread." + "sleep", "System." + "currentTimeMillis")
        val found = text.flatMap { (name, source) -> forbidden.filter { it in source }.map { "$name: $it" } }

        assertEquals(true to emptyList<String>(), (sources.size >= 10) to found)
    }

    @Test
    fun `TC-071 the anti-theft tests hold only fictitious positions, no hostname and no fingerprint`() {
        val position = Regex("""Pos\(\s*(-?\d+\.\d+)\s*,\s*(-?\d+\.\d+)\s*\)""")
        val offGrid = text.flatMap { (name, source) ->
            position.findAll(source).map { it.groupValues }
                .filterNot { (_, lat, lon) -> lat.toDouble() in 10.0..10.01 && lon.toDouble() == 20.0 }
                .map { "$name: ${it[0]}" }
                .toList()
        }
        val literal = Regex(""""([^"\n]*)"""")
        val hostname = Regex("""\b[a-z0-9-]+\.(com|net|org|es|io|dev|app|local)\b""")
        val fingerprint = Regex("""\b[0-9a-fA-F]{2}(:[0-9a-fA-F]{2}){15,}\b|\b[0-9a-fA-F]{40,}\b""")
        val leaks = text.flatMap { (name, source) ->
            literal.findAll(source).map { it.groupValues[1] }
                .flatMap { hostname.findAll(it) + fingerprint.findAll(it) }
                .map { "$name: ${it.value}" }
                .toList()
        }

        assertEquals(emptyList<String>(), offGrid + leaks)
    }

    private companion object {
        /** The anti-theft button's tests (#150) share this package; they are not part of #146 and keep their rules. */
        val ANTI_THEFT_BUTTON_FILES = setOf(
            "AntiTheftHarness.kt",
            "AntiTheftActivateTest.kt",
            "AntiTheftWireTest.kt",
            "AntiTheftPresentationTest.kt",
            "AntiTheftQueryTest.kt",
        )
    }
}
