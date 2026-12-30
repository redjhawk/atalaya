package com.jorge.locator.alerts

import com.jorge.locator.location.Clock
import kotlinx.coroutines.delay

/** Sleeps until the device clock reaches the target, so a clock jump never shortens a call. */
object ClockPause : Pause {
    override suspend fun until(clock: Clock, atMs: Long) {
        while (true) {
            val left = atMs - clock.nowMs()
            if (left <= 0) return
            delay(left)
        }
    }
}
