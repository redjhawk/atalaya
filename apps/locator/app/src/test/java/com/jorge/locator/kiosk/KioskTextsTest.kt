package com.jorge.locator.kiosk

import com.jorge.locator.FakeBatteryMonitor
import com.jorge.locator.FakeClock
import com.jorge.locator.commands.FakeScheduler
import com.jorge.locator.location.Battery
import org.junit.Assert.assertEquals
import org.junit.Test

class KioskTextsTest {
    // 22 December 2026 is a Tuesday (the 23rd of testcases.md is a Wednesday).

    @Test
    fun `TC-032 the kiosk shows 24 h time, the Spanish date and the battery`() {
        val texts = kioskTexts(ms("2026-12-22T07:05"), MADRID, Battery(85, false))

        assertEquals(KioskTexts("07:05", "martes, 22 de diciembre", "85 %"), texts)
    }

    @Test
    fun `TC-032 a charging battery says cargando`() {
        val texts = kioskTexts(ms("2026-12-22T07:05"), MADRID, Battery(85, true))

        assertEquals("85 % cargando", texts.battery)
    }

    @Test
    fun `TC-034 time and battery refresh within the minute`() {
        val clock = FakeClock(ms("2026-12-22T07:05:20"))
        val battery = FakeBatteryMonitor(Battery(85, false))
        val ticker = FakeScheduler()
        val rendered = mutableListOf<KioskTexts>()
        val refresher = KioskRefresher(clock, SettableZone(MADRID), battery, ticker) { rendered += it }

        refresher.start()
        val first = rendered.lastOrNull()
        battery.report(Battery(84, false))
        val afterBattery = rendered.lastOrNull()?.battery
        clock.nowMs = ms("2026-12-22T07:06")
        ticker.runNext()
        val afterTick = rendered.lastOrNull()?.time

        assertEquals(
            listOf<Any?>(KioskTexts("07:05", "martes, 22 de diciembre", "85 %"), 40_000L, "84 %", "07:06"),
            listOf(first, ticker.waits.firstOrNull(), afterBattery, afterTick),
        )
    }

    @Test
    fun `TC-034 the date changes at midnight`() {
        val clock = FakeClock(ms("2026-12-22T23:59"))
        val ticker = FakeScheduler()
        val rendered = mutableListOf<KioskTexts>()
        val refresher =
            KioskRefresher(clock, SettableZone(MADRID), FakeBatteryMonitor(Battery(85, false)), ticker) { rendered += it }

        refresher.start()
        clock.nowMs = ms("2026-12-23T00:00")
        ticker.runNext()

        assertEquals(
            KioskTexts("00:00", "miércoles, 23 de diciembre", "85 %"),
            rendered.lastOrNull(),
        )
    }
}
