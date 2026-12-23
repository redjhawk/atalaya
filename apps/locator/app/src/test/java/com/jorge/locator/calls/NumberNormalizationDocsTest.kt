package com.jorge.locator.calls

import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File

/** The normalization wording of the locator README call policy section (FR-CALLSCREEN-025, #197). */
class NumberNormalizationDocsTest {
    /** Unit tests run from the app module directory. */
    private val readme: String =
        listOf(File("../README.md"), File("apps/locator/README.md")).first { it.exists() }.readText()

    /** The `## Call policy` section, lowercase, with line breaks folded into spaces; empty when missing. */
    private val section: String = run {
        val lines = readme.lines()
        val start = lines.indexOfFirst { it.trim().equals("## Call policy", ignoreCase = true) }
        if (start < 0) {
            ""
        } else {
            val rest = lines.drop(start + 1)
            val end = rest.indexOfFirst { it.startsWith("## ") }.let { if (it < 0) rest.size else it }
            rest.take(end).joinToString(" ").lowercase().replace(Regex("\\s+"), " ")
        }
    }

    @Test
    fun `TC-122 the README says numbers normalize by the numbering plan of any region and invalid ones are blocked`() {
        val required = listOf(
            "default region",
            "numbering plan of any region",
            "not valid in the region",
            "blocked while the restriction is active",
        )

        assertEquals(emptyList<String>(), required.filterNot { it in section })
    }
}
