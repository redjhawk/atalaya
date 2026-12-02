package com.jorge.locator.tracking

import com.jorge.locator.location.Reading
import kotlin.math.asin
import kotlin.math.cos
import kotlin.math.sin
import kotlin.math.sqrt

private val POINT_PROVIDERS = setOf("gps", "fused", "network")
private const val EARTH_RADIUS_M = 6_371_008.8

/** A reading that may become a point: a known provider, finite coordinates in range and a known accuracy. */
internal fun Reading.isValidPoint(): Boolean =
    prov in POINT_PROVIDERS &&
        lat.isFinite() && lon.isFinite() && acc.isFinite() &&
        lat in -90.0..90.0 && lon in -180.0..180.0 && acc >= 0.0

/** Haversine distance in metres. */
internal fun distanceM(aLat: Double, aLon: Double, bLat: Double, bLon: Double): Double {
    val dLat = Math.toRadians(bLat - aLat)
    val dLon = Math.toRadians(bLon - aLon)
    val h = sin(dLat / 2).let { it * it } +
        cos(Math.toRadians(aLat)) * cos(Math.toRadians(bLat)) * sin(dLon / 2).let { it * it }
    return 2 * EARTH_RADIUS_M * asin(sqrt(h.coerceAtMost(1.0)))
}
