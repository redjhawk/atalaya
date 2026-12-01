package com.jorge.locator.location

import kotlinx.serialization.Serializable

@Serializable
data class Fix(val lat: Double, val lon: Double, val acc: Double, val ts: Long, val prov: String)

/** Copies the reading unchanged; the fix time is the reading time, never the clock. */
fun Reading.toFix(prov: String = this.prov): Fix = Fix(lat = lat, lon = lon, acc = acc, ts = timeMs, prov = prov)
