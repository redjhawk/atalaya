package com.jorge.locator.alerts

import com.jorge.locator.location.Fix
import org.junit.Assert.assertEquals
import org.junit.Test
import java.time.LocalDateTime
import java.time.ZoneId
import java.util.Locale

/** The SMS texts (FR-ANTIALERT-045, 046). 5 January 2026, Europe/Madrid (UTC+1). */
class AlertTextsTest {
    private val athens: ZoneId = ZoneId.of("Europe/Athens")

    private fun at(local: String, zone: ZoneId = MADRID): Long =
        LocalDateTime.parse(local).atZone(zone).toInstant().toEpochMilli()

    private fun text(type: String, local: String, zone: ZoneId = MADRID, fix: Fix? = null, now: String = local): String {
        val atMs = at(local, zone)
        return AlertTexts.sms(type, atMs, atMs + HOUR_MS, DEVICE_NAME, zone, fix, at(now, zone))
    }

    private fun location(fix: Fix?, now: String = "2026-01-05T10:05"): String =
        text("ACTIVATED", now, fix = fix).substringAfter('\n')

    private fun fixAt(local: String, lat: Double = 40.0, lon: Double = -3.0, acc: Double = 12.4) =
        Fix(lat, lon, acc, at(local), "fused")

    @Test
    fun `TC-057 the four texts name the type, the device and the hour, followed by the location line`() {
        assertEquals(
            listOf(
                "Atalaya: modo antirrobo ACTIVADO en Móvil de ejemplo, 10:05\nSin ubicación",
                "Atalaya: modo antirrobo RENOVADO en Móvil de ejemplo hasta las 11:20\nSin ubicación",
                "Atalaya: modo antirrobo DESACTIVADO en Móvil de ejemplo, 10:40\nSin ubicación",
                "Atalaya: modo antirrobo TERMINADO en Móvil de ejemplo a las 11:05 (1 hora sin renovar)\nSin ubicación",
            ),
            listOf(
                text("ACTIVATED", "2026-01-05T10:05"),
                text("RENEWED", "2026-01-05T10:20"),
                text("DEACTIVATED", "2026-01-05T10:40"),
                text("EXPIRED", "2026-01-05T11:05"),
            ),
        )
    }

    @Test
    fun `TC-057 another device zone shifts the hour`() {
        val atMs = at("2026-01-05T10:05")

        assertEquals(
            "Atalaya: modo antirrobo ACTIVADO en Móvil de ejemplo, 11:05",
            AlertTexts.sms("ACTIVATED", atMs, atMs + HOUR_MS, DEVICE_NAME, athens, null, atMs).lines().first(),
        )
    }

    @Test
    fun `TC-057 a renewal at 23 30 ends at 00 30`() {
        assertEquals(
            "Atalaya: modo antirrobo RENOVADO en Móvil de ejemplo hasta las 00:30",
            text("RENEWED", "2026-01-05T23:30").lines().first(),
        )
    }

    @Test
    fun `TC-058 the location line has the fix time, the rounded accuracy and the map link`() {
        assertEquals(
            "Ubicación de las 10:04, ±12 m: " +
                "https://www.openstreetmap.org/?mlat=40.00000&mlon=-3.00000#map=17/40.00000/-3.00000",
            location(fixAt("2026-01-05T10:04")),
        )
    }

    @Test
    fun `TC-058 accuracy 12_5 and 12_6 round to 13 m`() {
        assertEquals(
            listOf(true, true),
            listOf(12.5, 12.6).map { "±13 m:" in location(fixAt("2026-01-05T10:04", acc = it)) },
        )
    }

    @Test
    fun `TC-058 coordinates have five decimals and keep the sign`() {
        assertEquals(
            "Ubicación de las 10:04, ±12 m: " +
                "https://www.openstreetmap.org/?mlat=40.12346&mlon=-3.00000#map=17/40.12346/-3.00000",
            location(fixAt("2026-01-05T10:04", lat = 40.123456)),
        )
    }

    @Test
    fun `TC-058 a comma decimal default locale still writes a decimal point`() {
        val previous = Locale.getDefault()
        val line = try {
            Locale.setDefault(Locale.GERMANY)
            location(fixAt("2026-01-05T10:04"))
        } finally {
            Locale.setDefault(previous)
        }

        assertEquals(
            "Ubicación de las 10:04, ±12 m: " +
                "https://www.openstreetmap.org/?mlat=40.00000&mlon=-3.00000#map=17/40.00000/-3.00000",
            line,
        )
    }

    @Test
    fun `TC-058 a fix of the previous day shows its date`() {
        assertEquals(
            "Ubicación de las 04/01 23:50, ±12 m: " +
                "https://www.openstreetmap.org/?mlat=40.00000&mlon=-3.00000#map=17/40.00000/-3.00000",
            location(fixAt("2026-01-04T23:50")),
        )
    }

    @Test
    fun `TC-058 without a fix the line says so`() {
        assertEquals("Sin ubicación", location(null))
    }
}
