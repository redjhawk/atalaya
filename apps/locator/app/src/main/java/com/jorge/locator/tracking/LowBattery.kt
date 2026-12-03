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
@Suppress("UNUSED_PARAMETER")
fun reducedAfter(reduced: Boolean, battery: Battery?): Boolean = false // TODO(#85): not implemented
