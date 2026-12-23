package com.jorge.locator.kiosk

import kotlinx.serialization.SerializationException
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import java.time.DayOfWeek
import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.ZoneId

/** One lock schedule as the server sends it (#127): days, start and end in minutes of the local day. */
data class LockSchedule(val days: Set<DayOfWeek>, val startMin: Int, val endMin: Int, val enabled: Boolean)

@Serializable
private data class WireSchedule(val days: List<String>, val start: String, val end: String, val enabled: Boolean)

@Serializable
private data class WireSchedules(val schedules: List<WireSchedule>)

private val ScheduleJson = Json { ignoreUnknownKeys = true }

private val DAYS = listOf("mon", "tue", "wed", "thu", "fri", "sat", "sun")
    .zip(DayOfWeek.values()).toMap()

private val HHMM = Regex("([01][0-9]|2[0-3]):[0-5][0-9]")

private fun minutesOf(hhmm: String): Int? =
    if (HHMM.matches(hhmm)) hhmm.substring(0, 2).toInt() * 60 + hhmm.substring(3, 5).toInt() else null

private fun hhmm(minutes: Int): String = "%02d:%02d".format(minutes / 60, minutes % 60)

private fun WireSchedule.toSchedule(): LockSchedule? {
    val parsedDays = days.map { DAYS[it] ?: return null }.toSet()
    val startMin = minutesOf(start) ?: return null
    val endMin = minutesOf(end) ?: return null
    if (parsedDays.isEmpty() || startMin == endMin) return null
    return LockSchedule(parsedDays, startMin, endMin, enabled)
}

/** The schedules of a `GET /lock-schedules/{device}` body; null when the body is not exactly that shape. */
fun parseSchedules(json: String): List<LockSchedule>? {
    val wire = try {
        ScheduleJson.decodeFromString<WireSchedules>(json)
    } catch (e: SerializationException) {
        return null
    } catch (e: IllegalArgumentException) {
        return null
    }
    return wire.schedules.map { it.toSchedule() ?: return null }
}

/** The same shape, for the file. */
fun encodeSchedules(set: List<LockSchedule>): String {
    val names = DAYS.entries.associate { (name, day) -> day to name }
    val wire = set.map { s ->
        WireSchedule(s.days.sorted().map { names.getValue(it) }, hhmm(s.startMin), hhmm(s.endMin), s.enabled)
    }
    return ScheduleJson.encodeToString(WireSchedules(wire))
}

/** The instant of [minutes] on [date] in [zone]: a gap gives the jump, an overlap the earlier instant. */
private fun local(date: LocalDate, minutes: Int, zone: ZoneId): Long {
    val ldt = LocalDateTime.of(date, LocalTime.of(minutes / 60, minutes % 60))
    val offsets = zone.rules.getValidOffsets(ldt)
    val instant = if (offsets.isEmpty()) zone.rules.getTransition(ldt).instant else ldt.toInstant(offsets.first())
    return instant.toEpochMilli()
}

/** Start and end instants of every enabled slot starting on [date]. */
private fun slots(set: List<LockSchedule>, zone: ZoneId, date: LocalDate): List<Pair<Long, Long>> =
    set.filter { it.enabled && date.dayOfWeek in it.days }.map { s ->
        val endDate = if (s.startMin > s.endMin) date.plusDays(1) else date
        local(date, s.startMin, zone) to local(endDate, s.endMin, zone)
    }

private fun localDate(atMs: Long, zone: ZoneId): LocalDate = Instant.ofEpochMilli(atMs).atZone(zone).toLocalDate()

/** True when [atMs] lies inside a slot of [set] in [zone]. */
fun covered(set: List<LockSchedule>, zone: ZoneId, atMs: Long): Boolean {
    val today = localDate(atMs, zone)
    return listOf(today.minusDays(1), today).flatMap { slots(set, zone, it) }.any { (start, end) -> atMs in start until end }
}

/** The first boundary strictly after [afterMs]; null when there is none. */
fun nextChange(set: List<LockSchedule>, zone: ZoneId, afterMs: Long): Long? {
    val today = localDate(afterMs, zone)
    return (-1L..8L).flatMap { slots(set, zone, today.plusDays(it)) }
        .flatMap { (start, end) -> listOf(start, end) }
        .filter { it > afterMs }
        .minOrNull()
}

/** True when a boundary lies in (afterMs, upToMs]. */
fun changedBetween(set: List<LockSchedule>, zone: ZoneId, afterMs: Long, upToMs: Long): Boolean =
    nextChange(set, zone, afterMs)?.let { it <= upToMs } ?: false
