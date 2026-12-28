package com.jorge.locator.antitheft

import com.jorge.locator.foreground.BOOT
import com.jorge.locator.foreground.BUSY
import com.jorge.locator.foreground.IDLE
import com.jorge.locator.foreground.SHELL
import com.jorge.locator.foreground.StartIntent
import com.jorge.locator.queue.H
import com.jorge.locator.tracking.LOW
import com.jorge.locator.tracking.TrackingHarness
import com.jorge.locator.tracking.TrackingTestBase
import org.junit.Assert.assertEquals
import org.junit.Test

/** No switch and an unchanged notification (FR-ATTRACK-014, -015). Times are ms after T0. */
class HighFrequencyDiscreetTest : TrackingTestBase() {
    /** Every start the device can receive besides the server state: shell, explicit intents with invented extras. */
    private fun TrackingHarness.everyOtherStart() {
        start(SHELL)
        start(StartIntent(extraKeys = setOf("anti_theft", "high_frequency")))
        start(StartIntent(action = "com.jorge.locator.action.ANTI_THEFT", extraKeys = setOf("anti_theft")))
        start(BOOT)
        dismiss()
        requestFix()
        at(nowMs + 10_000)
    }

    @Test
    fun `TC-065 no start, extra, dismissal or one-shot enters high frequency`() {
        val outcome = run {
            val d = device(antiTheft = true)
            d.start(BOOT)
            d.at(60_000)
            d.everyOtherStart()
            listOf(d.everHighFrequency(), d.tracking.activeRequests.size)
        }

        assertEquals(listOf(false, 1), outcome)
    }

    @Test
    fun `TC-065 no start, extra, dismissal or one-shot leaves high frequency, only the server state does`() {
        val outcome = run {
            val d = device(antiTheft = true)
            d.start(BOOT)
            d.at(60_000)
            d.activate(H)
            val closed = d.closedCount()
            d.everyOtherStart()
            val kept = listOf(d.inHighFrequency(), d.closedCount() - closed)
            d.deactivate()
            listOf(kept, d.inHighFrequency(), d.tracking.activeRequests.size)
        }

        assertEquals(listOf(listOf(true, 0), false, 1), outcome)
    }

    @Test
    fun `TC-066 entering and leaving never publishes the notification again`() {
        val outcome = run {
            val d = device(antiTheft = true)
            d.start(BOOT)
            d.at(60_000)
            val shown = d.surface.events.toList()
            d.activate(H)
            d.at(120_000)
            d.deactivate()
            d.at(180_000)
            d.activate(H)
            d.at(240_000)
            listOf(d.inHighFrequency(), d.surface.events == shown, d.surface.visibleTexts, d.surface.inconsistentStates)
        }

        assertEquals(listOf(true, true, listOf(IDLE), 0), outcome)
    }

    @Test
    fun `TC-066 the reduced text stays during high frequency at 12 % and a one-shot shows the busy text`() {
        val outcome = run {
            val d = device(antiTheft = true)
            d.batteryAtStart(12)
            d.start(BOOT)
            d.at(60_000)
            d.activate(H)
            val inside = d.surface.visibleTexts
            d.dismiss()
            val afterDismissal = d.surface.visibleTexts
            d.requestFix()
            val busy = d.surface.visibleTexts
            d.at(120_000)
            listOf(inside, afterDismissal, busy, d.surface.visibleTexts, d.inHighFrequency())
        }

        assertEquals(listOf(listOf(LOW), listOf(LOW), listOf(BUSY), listOf(LOW), true), outcome)
    }

    @Test
    fun `TC-067 no published text, channel or action names the anti-theft mode`() {
        val found = run {
            val d = device(antiTheft = true)
            d.start(BOOT)
            d.at(60_000)
            d.activate(H)
            val entered = d.inHighFrequency()
            d.requestFix()
            d.at(120_000)
            d.dismiss()
            d.battery(12, false)
            d.deactivate()
            val published = d.surface.shown.flatMap {
                listOf(it.text, it.channel.id, it.channel.name, it.expandedText.orEmpty()) + it.actions
            }
            entered to listOf("antirrobo", "anti_theft", "alta frecuencia", "anti-theft").filter { word ->
                published.any { word in it.lowercase() }
            }
        }

        assertEquals(true to emptyList<String>(), found)
    }
}
