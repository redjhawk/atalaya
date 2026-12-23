package com.jorge.locator.kiosk

import com.jorge.locator.commands.Cancellable
import com.jorge.locator.commands.Scheduler
import com.jorge.locator.location.Battery
import com.jorge.locator.location.Clock
import com.jorge.locator.tracking.BatteryMonitor
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale

/** What the kiosk shows. */
data class KioskTexts(val time: String, val date: String, val battery: String)

private val TIME = DateTimeFormatter.ofPattern("HH:mm")
private val DATE = DateTimeFormatter.ofPattern("EEEE, d 'de' MMMM", Locale("es"))
private const val MINUTE_MS = 60_000L

fun kioskTexts(nowMs: Long, zone: ZoneId, battery: Battery?): KioskTexts {
    val at = Instant.ofEpochMilli(nowMs).atZone(zone)
    val level = battery?.let { "${it.level} %" + if (it.charging) " cargando" else "" }.orEmpty()
    return KioskTexts(TIME.format(at), DATE.format(at), level)
}

/** Renders the kiosk texts at once, on each battery change and at each minute boundary. */
class KioskRefresher(
    private val clock: Clock,
    private val zone: DeviceZone,
    private val battery: BatteryMonitor,
    private val ticker: Scheduler,
    private val render: (KioskTexts) -> Unit,
) {
    private var current: Battery? = null
    private var tick: Cancellable? = null

    fun start() {
        current = battery.start { changed ->
            current = changed
            renderNow()
        }
        renderNow()
        armTick()
    }

    fun stop() {
        tick?.cancel()
        tick = null
        battery.stop()
    }

    private fun renderNow() = render(kioskTexts(clock.nowMs(), zone.zone(), current))

    private fun armTick() {
        tick = ticker.schedule(MINUTE_MS - clock.nowMs() % MINUTE_MS) {
            renderNow()
            armTick()
        }
    }
}
