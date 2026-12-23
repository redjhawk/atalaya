package com.jorge.locator.kiosk

import java.io.File

/** The last schedules fetched, in `lock-schedules.json`; null when never fetched or unreadable. */
class ScheduleStore(private val dir: File) {
    fun load(): List<LockSchedule>? = null

    fun save(set: List<LockSchedule>) {
    }
}

enum class OrderType { LOCK, UNLOCK }

/** The order in force and when it was received. */
data class Order(val type: OrderType, val atMs: Long)

/** The order in force, in `lock-order.json`; `save(null)` removes it. */
class OrderStore(private val dir: File) {
    fun load(): Order? = null

    fun save(order: Order?) {
    }
}
