package com.jorge.locator.kiosk

import com.jorge.locator.queue.writeAtomically
import kotlinx.serialization.SerializationException
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import java.io.File
import java.io.IOException

private fun readOrNull(file: File): String? = try {
    if (file.isFile) file.readText() else null
} catch (e: IOException) {
    null
}

/** The last schedules fetched, in `lock-schedules.json`; null when never fetched or unreadable. */
class ScheduleStore(private val dir: File) {
    private val file = File(dir, "lock-schedules.json")

    fun load(): List<LockSchedule>? = readOrNull(file)?.let(::parseSchedules)

    fun save(set: List<LockSchedule>) {
        try {
            writeAtomically(file, encodeSchedules(set))
        } catch (e: IOException) {
            // The controller keeps the set in memory until the process dies.
        }
    }
}

/** The kiosk state decided, published in `kiosk-state` for the agent (contract agent-kiosk-hardening 1). */
class KioskStateStore(private val dir: File) {
    private val file = File(dir, "kiosk-state")

    /** Writes `LOCKED\n` or `NORMAL\n` atomically; false when the write failed. Never throws. */
    fun publish(locked: Boolean): Boolean = try {
        writeAtomically(file, if (locked) "LOCKED\n" else "NORMAL\n")
        true
    } catch (e: IOException) {
        false
    }
}

enum class OrderType { LOCK, UNLOCK }

/** The order in force and when it was received. */
data class Order(val type: OrderType, val atMs: Long)

@Serializable
private data class WireOrder(val type: OrderType, val at: Long)

private val OrderJson = Json { ignoreUnknownKeys = true }

/** The order in force, in `lock-order.json`; `save(null)` removes it. */
class OrderStore(private val dir: File) {
    private val file = File(dir, "lock-order.json")

    fun load(): Order? {
        val text = readOrNull(file) ?: return null
        return try {
            OrderJson.decodeFromString<WireOrder>(text).let { Order(it.type, it.at) }
        } catch (e: SerializationException) {
            null
        } catch (e: IllegalArgumentException) {
            null
        }
    }

    fun save(order: Order?) {
        try {
            if (order == null) {
                file.delete()
            } else {
                writeAtomically(file, OrderJson.encodeToString(WireOrder(order.type, order.atMs)))
            }
        } catch (e: IOException) {
            // The controller keeps the order in memory until the process dies.
        }
    }
}
