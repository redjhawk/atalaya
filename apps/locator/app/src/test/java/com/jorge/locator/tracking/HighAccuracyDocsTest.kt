package com.jorge.locator.tracking

import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File

/** Checks on the documentation and test sources of #112; the device checks themselves stay manual. */
class HighAccuracyDocsTest {
    /** The locator README; unit tests run from the app module directory. */
    private val readme: String =
        listOf(File("../README.md"), File("apps/locator/README.md")).first { it.exists() }.readText()

    @Test
    fun `TC-021 the tracking positions of the tests are the fictitious grid around 10, 20`() {
        val positions = listOf(P0, P1, P2, P3, P4, P5, P6, NEAR0, FAR1) + (0..4).map { near(it) }

        assertEquals(
            emptyList<Pos>(),
            positions.filterNot { it.lat in 10.0..10.01 && it.lon == 20.0 },
        )
    }

    @Test
    fun `TC-022 the README no longer describes hybrid accuracy`() {
        val hybrid = listOf("Hybrid accuracy", "3 readings in a row", "worse than\n  100 m").filter { it in readme }

        assertEquals(emptyList<String>(), hybrid)
    }

    @Test
    fun `TC-023 the README checklist words the gps line for the one-shot and high accuracy in motion`() {
        val checks = listOf(
            "outside the one-shot and high accuracy in motion" in readme,
            "`dumpsys batterystats`" in readme,
        )

        assertEquals(listOf(true, true), checks)
    }

    @Test
    fun `TC-024 the retired hybrid accuracy tests no longer exist`() {
        val retired = listOf("HybridRaiseTest", "HybridLowerTest", "HybridStillTest", "HybridEdgesTest")
            .filter { runCatching { Class.forName("com.jorge.locator.tracking.$it") }.isSuccess }

        assertEquals(emptyList<String>(), retired)
    }
}
