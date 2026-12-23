package com.jorge.locator.calls

import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File

/** The call policy section of the locator README (FR-CALLSCREEN-025). */
class CallsDocsTest {
    /** Unit tests run from the app module directory. */
    private val readme: String =
        listOf(File("../README.md"), File("apps/locator/README.md")).first { it.exists() }.readText()

    /** The text from the `## Call policy` heading to the next second-level heading, lowercase; empty when missing. */
    private val section: String = run {
        val lines = readme.lines()
        val start = lines.indexOfFirst { it.trim().equals("## Call policy", ignoreCase = true) }
        if (start < 0) {
            ""
        } else {
            val rest = lines.drop(start + 1)
            val end = rest.indexOfFirst { it.startsWith("## ") }.let { if (it < 0) rest.size else it }
            rest.take(end).joinToString("\n").lowercase()
        }
    }

    @Test
    fun `TC-050 the README call policy section covers modes, normalization, hidden, emergency, sync and privacy`() {
        val required = listOf(
            "`off`",
            "`all_contacts`",
            "`explicit_list`",
            "default region",
            "600 00 00 01",
            "`es`",
            "`fr`",
            "hidden",
            "emergency",
            "5 minutes",
            "saved policy",
            "service start",
            "`update_call_policy`",
            "no call log",
            "pm grant com.jorge.locator android.permission.read_contacts",
            "cmd role add-role-holder android.app.role.call_screening com.jorge.locator 0",
        )

        assertEquals(emptyList<String>(), required.filterNot { it in section })
    }

    @Test
    fun `TC-051 the README manual checklist has the call policy items for the reference device`() {
        val required = listOf(
            "android 14",
            "`explicit_list` without network",
            "allowed outgoing call is placed",
            "other outgoing call is cut",
            "do not ring",
            "contact with two numbers",
            "test emergency number",
            "after rebooting without network",
            "contact that is not in `explicit_list`",
        )

        assertEquals(emptyList<String>(), required.filterNot { it in section })
    }
}
