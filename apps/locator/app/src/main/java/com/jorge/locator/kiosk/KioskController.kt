package com.jorge.locator.kiosk

import com.jorge.locator.location.Clock
import java.time.ZoneId

/** The kiosk screen as Android shows it. */
interface KioskSurface {
    /** The kiosk is the visible, resumed screen. */
    val isInFront: Boolean

    /** The kiosk activity exists, in front or paused behind another screen. */
    val exists: Boolean

    /** False when Android refuses to show it. */
    fun show(): Boolean

    fun hide()
}

/** The alarm at the next schedule change. */
interface ChangeAlarm {
    fun canScheduleExact(): Boolean

    /** Replaces any earlier alarm; allowed while idle. */
    fun arm(atMs: Long, exact: Boolean)

    fun cancel()
}

/** The device time zone, read at each call. */
fun interface DeviceZone {
    fun zone(): ZoneId
}

/** Decides the kiosk state from the stored schedules and the order in force, and applies it. */
class KioskController(
    private val clock: Clock,
    private val zone: DeviceZone,
    private val schedules: ScheduleStore,
    private val orders: OrderStore,
    private val surface: KioskSurface,
    private val alarm: ChangeAlarm,
) {
    /** Start-up, alarm, time or zone change; true unless the show was refused. */
    @Synchronized
    fun reevaluate(): Boolean = false

    @Synchronized
    fun lock(): Boolean = false

    @Synchronized
    fun unlock(): Boolean = false

    @Synchronized
    fun replaceSchedules(set: List<LockSchedule>) {
    }

    @Synchronized
    fun replaceIfDifferent(set: List<LockSchedule>) {
    }
}
