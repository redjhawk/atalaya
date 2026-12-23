package com.jorge.locator.kiosk

import com.jorge.locator.commands.Scheduler
import com.jorge.locator.location.Battery
import com.jorge.locator.location.Clock
import com.jorge.locator.tracking.BatteryMonitor
import java.time.ZoneId

/** What the kiosk shows. */
data class KioskTexts(val time: String, val date: String, val battery: String)

fun kioskTexts(nowMs: Long, zone: ZoneId, battery: Battery?): KioskTexts = KioskTexts("", "", "")

/** Renders the kiosk texts at once, on each battery change and at each minute boundary. */
class KioskRefresher(
    private val clock: Clock,
    private val zone: DeviceZone,
    private val battery: BatteryMonitor,
    private val ticker: Scheduler,
    private val render: (KioskTexts) -> Unit,
) {
    fun start() {
    }

    fun stop() {
    }
}
