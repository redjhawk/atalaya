package com.jorge.locator.location

/** A position as the location source reports it; [timeMs] is the source's own time, never used for a fix. */
data class Reading(val lat: Double, val lon: Double, val acc: Double, val prov: String, val timeMs: Long? = null)

interface LocationSource {
    suspend fun read(): Reading
}
