package com.jorge.locator.antitheft

import com.jorge.locator.location.Battery

const val HIGH_FREQUENCY_MIN_PCT = 5

/** Under 5 % and unplugged; an unreadable battery is not low. */
fun batteryTooLow(battery: Battery?): Boolean =
    battery != null && !battery.charging && battery.level < HIGH_FREQUENCY_MIN_PCT

fun highFrequencyAt(state: AntiTheftState, battery: Battery?, nowMs: Long): Boolean =
    state.isActiveAt(nowMs) && !batteryTooLow(battery)
