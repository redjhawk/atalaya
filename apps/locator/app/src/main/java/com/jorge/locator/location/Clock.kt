package com.jorge.locator.location

/** Unix epoch milliseconds. */
fun interface Clock {
    fun nowMs(): Long
}

object WallClock : Clock {
    override fun nowMs() = System.currentTimeMillis()
}
