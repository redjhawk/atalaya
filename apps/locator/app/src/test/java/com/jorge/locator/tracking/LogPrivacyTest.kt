package com.jorge.locator.tracking

import com.jorge.locator.foreground.BOOT
import com.jorge.locator.foreground.SHELL
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.ByteArrayOutputStream
import java.io.PrintStream

class LogPrivacyTest : TrackingTestBase() {
    @Test
    fun `TC-158 no coordinate of any reading reaches standard output or error`() {
        val captured = ByteArrayOutputStream()
        val out = System.out
        val err = System.err
        val capture = PrintStream(captured, true, "UTF-8")
        val points = try {
            System.setOut(capture)
            System.setErr(capture)
            run {
                val d = device()
                d.start(BOOT)
                d.at(60_000)
                d.active(P0)
                d.at(120_000)
                d.active(P1)
                d.at(180_000)
                d.passive(P2)
                d.at(240_000)
                d.report(Activity.STILL)
                d.at(241_000)
                d.active(P3)
                d.at(300_000)
                d.start(SHELL)
                d.at(340_000)
                d.report(Activity.WALKING)
                d.at(400_000)
                d.active(d.reading(P5).copy(lat = 91.0))
                d.at(600_000)
                d.serverFixes().size
            }
        } finally {
            System.setOut(out)
            System.setErr(err)
        }
        val text = captured.toString("UTF-8")
        val found = listOf("10.0005", "10.001", "10.0015", "20.0", "1.234567", "2.345678", "91.0").filter { it in text }

        assertEquals(5 to emptyList<String>(), points to found)
    }
}
