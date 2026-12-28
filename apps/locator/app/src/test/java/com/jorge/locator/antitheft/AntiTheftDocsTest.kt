package com.jorge.locator.antitheft

import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File

/** The README describes high-frequency tracking and its manual checklist (FR-ATTRACK-021). */
class AntiTheftDocsTest {
    /** The locator README; unit tests run from the app module directory. */
    private val readme: String =
        listOf(File("../README.md"), File("apps/locator/README.md")).first { it.exists() }.readText()

    /** The section "Anti-theft high-frequency tracking", up to the next heading of the same level or higher. */
    private val section: String = run {
        val start = readme.indexOf("Anti-theft high-frequency tracking")
        if (start < 0) "" else readme.substring(start)
    }

    @Test
    fun `TC-072 the README describes high-frequency tracking in anti-theft mode`() {
        val described = listOf(
            "`ANTI_THEFT_CHANGED`",
            "service start",
            "connection opens",
            "no periodic query",
            "anti-theft.json",
            "without network",
            "5 %",
            "30 s",
            "`gps`",
            "every reading is a point",
            "`anti_theft`",
            "notification does not change",
            "normal tracking",
            "no switch",
        ).filterNot { it in section }

        assertEquals(emptyList<String>(), described)
    }

    @Test
    fun `TC-072 the README checklist has the device steps of high-frequency tracking`() {
        val steps = listOf(
            "activate from the panel",
            "within 60 s",
            "every 30 s",
            "Rastreo: antirrobo",
            "Rastreo activo",
            "`dumpsys location`",
            "deactivate",
            "stop point",
        ).filterNot { it in section }

        assertEquals(emptyList<String>(), steps)
    }
}
