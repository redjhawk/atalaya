package com.jorge.locator.antitheft

import org.junit.Assert.assertEquals
import org.junit.Test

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
