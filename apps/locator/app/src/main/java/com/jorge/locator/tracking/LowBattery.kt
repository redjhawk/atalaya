package com.jorge.locator.tracking

import com.jorge.locator.location.Battery

/** Battery level and charging as Android reports them; `null` is "unreadable". Callbacks on the main thread. */
interface BatteryMonitor {
    /** Starts reporting every battery change to [onChange]; returns the current battery, or null when unreadable. */
    fun start(onChange: (Battery?) -> Unit): Battery?

    fun stop()
}

const val ENTER_BELOW_PCT = 15
const val EXIT_AT_PCT = 20

/** Reduced tracking after [battery]: below 15 % and not charging enters; charging or 20 % or more leaves. */
fun reducedAfter(reduced: Boolean, battery: Battery?): Boolean = when {
    battery == null || battery.charging -> false
    battery.level < ENTER_BELOW_PCT -> true
    battery.level >= EXIT_AT_PCT -> false
    else -> reduced
}
