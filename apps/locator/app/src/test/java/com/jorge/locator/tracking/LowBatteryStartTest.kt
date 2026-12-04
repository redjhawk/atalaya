package com.jorge.locator.tracking

import com.jorge.locator.foreground.BOOT
import com.jorge.locator.foreground.BUSY
import com.jorge.locator.foreground.IDLE
import com.jorge.locator.foreground.SHELL
import com.jorge.locator.foreground.noPosition
import com.jorge.locator.location.Battery
import org.junit.Assert.assertEquals
import org.junit.Test

class LowBatteryStartTest : TrackingTestBase() {
    private val highKinds = setOf(RequestKind.HIGH)

    @Test
    fun `TC-220 every start reads the battery and only below 15 percent unplugged starts reduced`() {
        val starts = listOf<Pair<String, TrackingHarness.() -> Unit>>(
            "boot start" to { start(BOOT) },
            "restart" to { start(null) },
            "shell command" to { start(SHELL) },
        )
        val batteries = listOf("B(10, unplugged)", "B(17, unplugged)", "B(10, charging)", "unreadable", "throws")
        val outcomes = starts.flatMap { (startName, begin) ->
            batteries.map { name ->
                run {
                    val d = device(source = noPosition())
                    when (name) {
                        "B(10, unplugged)" -> d.battery.current = Battery(10, false)
                        "B(17, unplugged)" -> d.battery.current = Battery(17, false)
                        "B(10, charging)" -> d.battery.current = Battery(10, true)
                        "unreadable" -> d.battery.current = null
                        else -> d.battery.throws = true
                    }
                    d.begin()
                    d.at(60_000)
                    val idleTexts = d.surface.shown.map { it.text }.filter { it != BUSY }.distinct()
                    "$startName, $name" to listOf(
                        d.openShapes(),
                        idleTexts,
                        d.tracking.opened.none { it.kind in highKinds },
                    )
                }
            }
        }

        val reduced = listOf(listOf("reduced"), listOf(LOW), true)
        // Normal tracking moves with high accuracy (#112); only reduced tracking never opens a high request.
        val normal = listOf(listOf("moving"), listOf(IDLE), false)
        assertEquals(
            starts.flatMap { (startName, _) ->
                listOf(
                    "$startName, B(10, unplugged)" to reduced,
                    "$startName, B(17, unplugged)" to normal,
                    "$startName, B(10, charging)" to normal,
                    "$startName, unreadable" to normal,
                    "$startName, throws" to normal,
                )
            },
            outcomes,
        )
    }

    @Test
    fun `TC-221 a restart between 15 and 19 percent does not remember the reduced mode`() {
        val outcome = run {
            val d = device()
            d.reducedMoving()
            val before = d.openShapes()
            d.battery.current = Battery(17, false)
            d.restartInNewProcess()
            listOf(before, d.openShapes(), d.surface.visibleTexts)
        }

        assertEquals(listOf(listOf("reduced"), listOf("moving"), listOf(IDLE)), outcome)
    }
}
