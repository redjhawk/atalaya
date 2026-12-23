package com.jorge.locator.kiosk

import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File

/** Checks on the locator README and on the test sources of the kiosk (#128). */
class KioskDocsTest {
    /** Unit tests run from the app module directory. */
    private val readme: String =
        listOf(File("../README.md"), File("apps/locator/README.md")).first { it.exists() }.readText()

    private val testRoot: File =
        listOf(File("src/test"), File("apps/locator/app/src/test")).first { it.isDirectory }

    @Test
    fun `TC-041 the README describes the kiosk, its permissions and its manual checklist`() {
        val text = readme.lowercase()
        val required = listOf(
            "kiosk",
            "`lock`",
            "`unlock`",
            "`reload_lock_schedules`",
            "schedule_exact_alarm",
            "system_alert_window",
            "appops",
            "without network",
            "panel",
            "back",
            "recents",
            "emergency call",
            "alarm",
            "audio",
            "reboot",
        )

        assertEquals(emptyList<String>(), required.filterNot { it in text })
    }

    @Test
    fun `TC-041 the README gives a root command naming each kiosk permission`() {
        val commandLines = readme.lines().filter { "su " in it || "su -c" in it }
        val named = listOf("SCHEDULE_EXACT_ALARM", "SYSTEM_ALERT_WINDOW").filterNot { p -> commandLines.any { p in it } }

        assertEquals(emptyList<String>(), named)
    }

    @Test
    fun `TC-043 the kiosk tests hold no real hostname, fingerprint or coordinate`() {
        val files = File(testRoot, "java/com/jorge/locator/kiosk").walk().filter { it.extension == "kt" }.toList() +
            File(testRoot, "java/com/jorge/locator/foreground/KioskCoexistenceTest.kt")
        val suspicious = listOf(
            Regex("[0-9a-fA-F]{64}"),
            Regex("([0-9A-F]{2}:){31}[0-9A-F]{2}"),
            Regex("https?://(?!localhost|schemas\\.android\\.com)[a-z0-9.-]+\\.[a-z]{2,}"),
            Regex("-?\\d{1,3}\\.\\d{4,}\\s*,\\s*-?\\d{1,3}\\.\\d{4,}"),
        )
        val found = files.filter { it.isFile }.flatMap { file ->
            val text = file.readText()
            suspicious.filter { it.containsMatchIn(text) }.map { "${file.name}: ${it.pattern}" }
        }

        assertEquals(emptyList<String>() to 0, found to files.count { !it.isFile })
    }
}
