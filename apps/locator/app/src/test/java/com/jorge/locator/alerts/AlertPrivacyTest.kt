package com.jorge.locator.alerts

import kotlinx.serialization.json.jsonObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.PrintStream

/** Nothing of the alerts is logged; the store holds only the list and the unsent results (FR-ANTIALERT-056). */
class AlertPrivacyTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private val rigs = mutableListOf<AlertsRig>()

    private fun device(): AlertsRig = AlertsRig(tmp.newFolder()).also { rigs += it }

    @After
    fun stop() = rigs.forEach { it.close() }

    /** Alerts, failures of every kind, offline results, a restart and the end alert. */
    private fun everything(d: AlertsRig) {
        d.sms.script[NUM_B.number] = { SendOutcome.Failed(Reason.NO_SERVICE) }
        d.dialer.hangUpThrows = true
        d.answer(queryJson(pending = listOf(ev("ACTIVATED", ACT_AT))))
        d.reload()
        d.api.postDefault = { status(503, "database unavailable\n") }
        d.answer(queryJson(pending = listOf(ev("ACTIVATED", ACT_AT), ev("RENEWED", REN_AT), ev("RENEWED", REN_AT + 1))))
        d.reload()
        d.answer("""{"broken":""")
        d.reload()
        d.restart()
        d.sms.throwSecurity = true
        d.clock.nowMs = ENDS_AT
        d.started()
        d.endDue()
    }

    private val secrets = listOf(
        "600000000",
        "Ejemplo A",
        "Ejemplo B",
        "Móvil de ejemplo",
        "Atalaya:",
        "antirrobo",
        "openstreetmap",
        "40.0",
        "-3.0",
    )

    @Test
    fun `TC-069 no number, name, SMS text or coordinate reaches the standard output or error`() {
        val captured = ByteArrayOutputStream()
        val sink = PrintStream(captured, true, "UTF-8")
        val (out, err) = System.out to System.err
        System.setOut(sink)
        System.setErr(sink)
        try {
            everything(device())
        } finally {
            System.setOut(out)
            System.setErr(err)
        }
        val text = captured.toString("UTF-8")

        assertEquals(emptyList<String>(), secrets.filter { it in text })
    }

    @Test
    fun `TC-069 the store is one file with the list, the alerted events and the unsent results only`() {
        val d = device()
        everything(d)
        val files = d.dir.walk().filter { it.isFile }.map { it.name }.toList()
        val keys = tree(File(d.dir, "anti-theft-alerts.json").readText()).jsonObject.keys

        assertEquals(
            listOf("anti-theft-alerts.json") to setOf("device_name", "activation", "numbers", "alerted", "unsent"),
            files to keys,
        )
    }

    @Test
    fun `TC-069 the store holds no SMS text and no coordinate`() {
        val d = device()
        everything(d)
        val text = File(d.dir, "anti-theft-alerts.json").readText()

        assertEquals(emptyList<String>(), listOf("Atalaya:", "antirrobo", "openstreetmap", "40.0", "-3.0").filter { it in text })
    }

    /** Unit tests run from the app module directory. */
    private val alertsSources: File =
        listOf(File("src/main/java/com/jorge/locator/alerts"), File("apps/locator/app/src/main/java/com/jorge/locator/alerts"))
            .first { it.isDirectory }

    @Test
    fun `TC-069 the alerts sources print nothing`() {
        val never = listOf("println", "printStackTrace", "System.out", "System.err", "Timber")
        val found = alertsSources.walk().filter { it.extension == "kt" }.flatMap { file ->
            val text = file.readText()
            never.filter { it in text }.map { "${file.name}: $it" }
        }.toList()

        assertEquals(emptyList<String>(), found)
    }
}
