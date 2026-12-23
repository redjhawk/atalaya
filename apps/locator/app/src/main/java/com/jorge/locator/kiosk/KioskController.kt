package com.jorge.locator.kiosk

import com.jorge.locator.location.Clock
import java.time.ZoneId

/** The kiosk screen as Android shows it. */
interface KioskSurface {
    /** The kiosk is the visible, resumed screen. */
    val isInFront: Boolean

    /** The kiosk exists, even paused behind a call, an alarm or the lock screen. */
    val exists: Boolean get() = isInFront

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
    private var loaded = false
    private var set: List<LockSchedule> = emptyList()
    private var order: Order? = null

    private fun load() {
        if (loaded) return
        loaded = true
        set = schedules.load().orEmpty()
        order = orders.load()
    }

    /** Start-up, alarm, time or zone change; true unless the show was refused. */
    @Synchronized
    fun reevaluate(): Boolean {
        load()
        val now = clock.nowMs()
        val zone = zone.zone()
        order?.let {
            if (changedBetween(set, zone, it.atMs, now)) setOrder(null)
        }
        val locked = order?.let { it.type == OrderType.LOCK } ?: covered(set, zone, now)
        var ok = true
        if (locked && !surface.isInFront) {
            ok = surface.show()
        } else if (!locked && surface.exists) {
            surface.hide()
        }
        val next = nextChange(set, zone, now)
        if (next == null) alarm.cancel() else alarm.arm(next, alarm.canScheduleExact())
        return ok
    }

    @Synchronized
    fun lock(): Boolean = order(OrderType.LOCK)

    @Synchronized
    fun unlock(): Boolean = order(OrderType.UNLOCK)

    /** Saves the set, ends the order in force and applies. */
    @Synchronized
    fun replaceSchedules(set: List<LockSchedule>) {
        load()
        this.set = set
        schedules.save(set)
        setOrder(null)
        reevaluate()
    }

    /** Replaces the set only when it differs from the stored one. */
    @Synchronized
    fun replaceIfDifferent(set: List<LockSchedule>) {
        load()
        if (set != this.set) replaceSchedules(set)
    }

    private fun order(type: OrderType): Boolean {
        load()
        setOrder(Order(type, clock.nowMs()))
        return reevaluate()
    }

    private fun setOrder(value: Order?) {
        order = value
        orders.save(value)
    }
}
