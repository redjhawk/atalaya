package com.jorge.locator.location

/** A position as a source reports it; [timeMs] is the reading time (Android Location.time), Unix ms. */
data class Reading(val lat: Double, val lon: Double, val acc: Double, val prov: String, val timeMs: Long)

interface LocationSource {
    /** Fresh high-accuracy reading. null = no position; may throw (error) or never return. Cancellable. */
    suspend fun highAccuracy(): Reading?

    /** The last known location Android already holds, or null. */
    suspend fun lastKnown(): Reading?

    /** A network (WiFi/cell) location, or null. May never return. Cancellable. */
    suspend fun network(): Reading?
}
