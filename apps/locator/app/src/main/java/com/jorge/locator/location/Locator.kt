package com.jorge.locator.location

class Locator(private val source: LocationSource, private val clock: Clock) {
    // Stub: implemented in the development stage of #25.
    suspend fun fix(): Fix = Fix(0.0, 0.0, 0.0, 0L, "")
}
