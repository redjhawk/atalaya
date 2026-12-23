package com.jorge.locator.kiosk

import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File

/**
 * The README documents what the agent relies on (#192, contract agent-kiosk-hardening 1 and 2).
 *
 * Cases named in testcases.md but proven elsewhere: the agent's TC-001 to TC-043 and TC-009 live in
 * agent/tests/run.sh; the locator's existing TC-089 (allowed permissions) is in ManifestTest and must keep passing.
 */
class KioskHardeningDocsTest {
    private val readme: String =
        listOf(File("../README.md"), File("apps/locator/README.md")).first { it.exists() }.readText()

    @Test
    fun `TC-525 the README documents the kiosk state file and the KioskHome alias`() {
        val text = readme.lowercase()
        val required = listOf("kiosk-state", "locked", "normal", "atomic", "before", "kioskhome", "home")
        val literal = listOf("LOCKED", "NORMAL", "KioskHome").filterNot { it in readme }

        assertEquals(emptyList<String>(), required.filterNot { it in text } + literal)
    }
}
