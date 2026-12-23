package com.jorge.locator.kiosk

import java.time.DayOfWeek
import java.time.ZoneId

/** One lock schedule as the server sends it (#127): days, start and end in minutes of the local day. */
data class LockSchedule(val days: Set<DayOfWeek>, val startMin: Int, val endMin: Int, val enabled: Boolean)

/** The schedules of a `GET /lock-schedules/{device}` body; null when the body is not exactly that shape. */
fun parseSchedules(json: String): List<LockSchedule>? = null

/** The same shape, for the file. */
fun encodeSchedules(set: List<LockSchedule>): String = ""

/** True when [atMs] lies inside a slot of [set] in [zone]. */
fun covered(set: List<LockSchedule>, zone: ZoneId, atMs: Long): Boolean = false

/** The first boundary strictly after [afterMs]; null when there is none. */
fun nextChange(set: List<LockSchedule>, zone: ZoneId, afterMs: Long): Long? = null

/** True when a boundary lies in (afterMs, upToMs]. */
fun changedBetween(set: List<LockSchedule>, zone: ZoneId, afterMs: Long, upToMs: Long): Boolean = false
