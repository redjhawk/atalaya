package com.jorge.locator.antitheft

import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File

/** Checks on the locator README and on the anti-theft test sources (#233). */
class AntiTheftDocsTest {
    private val readme: String = locatorFile("../README.md").readText()

    @Test
    fun `TC-035 the README manual checklist covers the anti-theft section`() {
        val required = listOf(
            "Modo antirrobo",
            "activo hasta",
            "`ACTIVATED`",
            "`device`",
            "panel",
            "Modo antirrobo: inactivo",
            "no se pudo consultar",
            "No se pudo activar el modo antirrobo",
            "ningún botón salvo el del modo antirrobo",
        )

        assertEquals(emptyList<String>(), required.filterNot { it in readme })
    }

    @Test
    fun `TC-036 the anti-theft tests cover every locator case`() {
        val text = locatorFile("src/test/java/com/jorge/locator/antitheft").walk()
            .filter { it.extension == "kt" && it.name != "AntiTheftDocsTest.kt" }
            .joinToString("\n") { it.readText() }
        val cases = ((17..34) + (37..44)).filter { it != 35 && it != 36 }.map { "TC-0$it" }

        assertEquals(emptyList<String>(), cases.filterNot { it in text })
    }
}

/** The README describes high-frequency tracking and its manual checklist (FR-ATTRACK-021). */
class AntiTheftTrackingDocsTest {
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
