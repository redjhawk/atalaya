package com.jorge.locator.alerts

import com.jorge.locator.location.Fix
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale

/** The SMS text of an alert (FR-ANTIALERT-045, 046). */
object AlertTexts {
    private const val RENEWAL_MS = 3_600_000L
    private val hour = DateTimeFormatter.ofPattern("HH:mm", Locale.ROOT)
    private val dayHour = DateTimeFormatter.ofPattern("dd/MM HH:mm", Locale.ROOT)

    /** [endsAtMs] is not shown: a renewal always shows its own time plus one hour. */
    @Suppress("UNUSED_PARAMETER")
    fun sms(type: String, atMs: Long, endsAtMs: Long?, device: String, zone: ZoneId, fix: Fix?, nowMs: Long): String =
        firstLine(type, atMs, device, zone) + "\n" + locationLine(fix, zone, nowMs)

    private fun firstLine(type: String, atMs: Long, device: String, zone: ZoneId): String {
        val prefix = "Atalaya: modo antirrobo"
        return when (type) {
            ACTIVATED -> "$prefix ACTIVADO en $device, ${time(atMs, zone)}"
            RENEWED -> "$prefix RENOVADO en $device hasta las ${time(atMs + RENEWAL_MS, zone)}"
            DEACTIVATED -> "$prefix DESACTIVADO en $device, ${time(atMs, zone)}"
            else -> "$prefix TERMINADO en $device a las ${time(atMs, zone)} (1 hora sin renovar)"
        }
    }

    private fun locationLine(fix: Fix?, zone: ZoneId, nowMs: Long): String {
        if (fix == null) return "Sin ubicación"
        val fixTime = Instant.ofEpochMilli(fix.ts).atZone(zone)
        val sameDay = fixTime.toLocalDate() == Instant.ofEpochMilli(nowMs).atZone(zone).toLocalDate()
        val shown = (if (sameDay) hour else dayHour).format(fixTime)
        val accuracy = maxOf(0L, Math.round(fix.acc))
        val lat = String.format(Locale.ROOT, "%.5f", fix.lat)
        val lon = String.format(Locale.ROOT, "%.5f", fix.lon)
        return "Ubicación de las $shown, ±$accuracy m: " +
            "https://www.openstreetmap.org/?mlat=$lat&mlon=$lon#map=17/$lat/$lon"
    }

    private fun time(ms: Long, zone: ZoneId): String = hour.format(Instant.ofEpochMilli(ms).atZone(zone))
}

const val ACTIVATED = "ACTIVATED"
const val RENEWED = "RENEWED"
const val DEACTIVATED = "DEACTIVATED"
const val EXPIRED = "EXPIRED"
