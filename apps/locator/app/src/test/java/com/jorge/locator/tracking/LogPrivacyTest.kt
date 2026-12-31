package com.jorge.locator.tracking

import android.Manifest.permission.POST_NOTIFICATIONS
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

    @Test
    fun `TC-020 high accuracy moving, stop point and stop timeout log no coordinate`() {
        val captured = ByteArrayOutputStream()
        val out = System.out
        val err = System.err
        val capture = PrintStream(captured, true, "UTF-8")
        val kinds = try {
            System.setOut(capture)
            System.setErr(capture)
            run {
                val d = device()
                d.start(BOOT)
                listOf(8.0, 150.0, 12.0).forEachIndexed { k, acc ->
                    d.at(60_000L + k * 120_000L)
                    d.active(Pos(10.123 + 0.0005 * k, 20.456), acc = acc)
                }
                d.at(360_000)
                d.report(Activity.STILL)
                d.at(361_000)
                d.active(Pos(10.1245, 20.456), acc = 150.0)
                d.at(400_000)
                d.report(Activity.WALKING)
                d.at(460_000)
                d.active(Pos(10.125, 20.456), acc = 8.0)
                d.at(500_000)
                d.report(Activity.STILL)
                d.at(530_000)
                d.tracking.opened.map { it.kind }
            }
        } finally {
            System.setOut(out)
            System.setErr(err)
        }
        val text = captured.toString("UTF-8")
        val found = listOf("10.12", "20.45").filter { it in text }

        assertEquals(List(4) { RequestKind.HIGH } to emptyList<String>(), kinds to found)
    }

    @Test
    fun `TC-241 entering and leaving reduced tracking logs no coordinate`() {
        val captured = ByteArrayOutputStream()
        val out = System.out
        val err = System.err
        val capture = PrintStream(captured, true, "UTF-8")
        val shapes = try {
            System.setOut(capture)
            System.setErr(capture)
            run {
                val d = device()
                d.reducedMoving()
                val seen = mutableListOf(d.openShapes())
                listOf(60_000L, 960_000L, 1_860_000L, 2_760_000L, 3_660_000L).forEachIndexed { k, t ->
                    d.at(t)
                    d.active(Pos(10.123 + 0.0005 * k, 20.456))
                }
                d.at(3_700_000)
                d.battery(14, true)
                seen += d.openShapes()
                d.at(3_760_000)
                d.battery(14, false)
                seen += d.openShapes()
                seen
            }
        } finally {
            System.setOut(out)
            System.setErr(err)
        }
        val text = captured.toString("UTF-8")
        val found = listOf("10.12", "20.45").filter { it in text }

        assertEquals(
            listOf(listOf("reduced"), listOf("moving"), listOf("reduced")) to
                emptyList<String>(),
            shapes to found,
        )
    }

    @Test
    fun `TC-068 entering, renewing and leaving high-frequency tracking logs no coordinate`() {
        val captured = ByteArrayOutputStream()
        val out = System.out
        val err = System.err
        val capture = PrintStream(captured, true, "UTF-8")
        val outcome = try {
            System.setOut(capture)
            System.setErr(capture)
            run {
                val d = device(antiTheft = true)
                d.start(BOOT)
                d.at(60_000)
                d.activate(3_600_000)
                val entered = d.inHighFrequency()
                (1..4).forEach { k ->
                    d.at(60_000L + 30_000L * k)
                    d.active(Pos(10.123 + 0.0001 * k, 20.456))
                }
                d.activate(7_200_000)
                d.at(300_000)
                d.passive(Pos(10.125, 20.456))
                d.deactivate()
                entered to d.serverFixes().size
            }
        } finally {
            System.setOut(out)
            System.setErr(err)
        }
        val text = captured.toString("UTF-8")
        val found = listOf("10.12", "20.45", "1012", "2045").filter { it in text }

        assertEquals((true to 5) to emptyList<String>(), outcome to found)
    }

    @Test
    fun `TC-276 reporting the tracking state logs no coordinate`() {
        val captured = ByteArrayOutputStream()
        val out = System.out
        val err = System.err
        val capture = PrintStream(captured, true, "UTF-8")
        val samples = try {
            System.setOut(capture)
            System.setErr(capture)
            listOf<Pair<Array<String>, TrackingHarness.() -> Unit>>(
                WITH_RECOGNITION to { stillThenFixRun() },
                WITH_RECOGNITION to { reducedRun(still = true) },
                arrayOf(POST_NOTIFICATIONS) to { withoutPermissionRun(SHELL) },
            ).sumOf { (permissions, scenario) ->
                run {
                    val d = device(permissions = permissions)
                    d.scenario()
                    d.serverSamples().size
                }
            }
        } finally {
            System.setOut(out)
            System.setErr(err)
        }
        val text = captured.toString("UTF-8")
        val found = listOf("10.0", "20.0", "1.234567", "2.345678").filter { it in text }

        assertEquals(true to emptyList<String>(), (samples >= 7) to found)
    }
}
