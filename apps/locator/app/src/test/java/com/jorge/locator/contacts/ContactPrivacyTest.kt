package com.jorge.locator.contacts

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.ByteArrayOutputStream
import java.io.PrintStream

/** No agenda data in logs, error messages or storage (FR-LOCCONTACTS-020, FR-LOCCONTACTS-021). */
class ContactPrivacyTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private val agendaData = listOf("Ana Ejemplo", "600 000 001", "600000001", "+34600000001", "+15555550101")

    @Test
    fun `TC-038 no log line or error message of any sync path carries a name or number`() {
        val captured = ByteArrayOutputStream()
        val sink = PrintStream(captured, true)
        val (out, err) = System.out to System.err
        val errors = mutableListOf<String>()
        System.setOut(sink)
        System.setErr(sink)
        try {
            contactTest(
                tmp.newFolder(),
                contact("Ana Ejemplo", "600 000 001", "+1 555-555-0101", "abc", "*123#"),
            ) {
                api.policyAnswers += policyAnswer("ES").setBody("{not json")
                script += Answer.Status(503)
                script += Answer.Refused
                script += Answer.NoResponse
                val calls = listOf(
                    { start() },
                    { at(30 * SECOND) },
                    { at(90 * SECOND) },
                    { at(210 * SECOND) },
                    {
                        source.failure = IllegalStateException("unreadable Ana Ejemplo 600 000 001")
                        changed()
                        at(230 * SECOND)
                    },
                )
                calls.forEach { call -> runCatching { call() }.exceptionOrNull()?.let { errors += it.toString() } }
            }
        } finally {
            System.setOut(out)
            System.setErr(err)
        }
        val text = captured.toString() + errors.joinToString("\n")

        assertEquals(emptyList<String>(), agendaData.filter { it in text })
    }

    @Test
    fun `TC-039 the locator storage holds only the region and the next sync time`() =
        contactTest(tmp.newFolder(), contact("Ana Ejemplo", "600 000 001", "+1 555-555-0101")) {
            api.policyAnswers += policyAnswer("US")
            start()
            val files = dir.walk().filter { it.isFile }.toList()
            val text = files.joinToString("\n") { String(it.readBytes(), Charsets.ISO_8859_1) }
            val keys = files.singleOrNull()?.let { Json.parseToJsonElement(it.readText()).jsonObject.keys }

            assertEquals(
                listOf(listOf(SYNC_FILE), emptyList<String>(), setOf("region", "due_at"), true),
                listOf(files.map { it.name }, agendaData.filter { it in text }, keys, "\"US\"" in text),
            )
        }
}
