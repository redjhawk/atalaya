package com.jorge.locator.location

/** Turns a reading of the location source into a fix, timed by the injected clock. */
class Locator(private val source: LocationSource, private val clock: Clock) {
    suspend fun fix(): Fix {
        val reading = source.read()
        return Fix(lat = reading.lat, lon = reading.lon, acc = reading.acc, ts = clock.nowMs(), prov = reading.prov)
    }
}
