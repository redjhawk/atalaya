package com.jorge.locator.antitheft

import com.jorge.locator.location.Battery

const val HIGH_FREQUENCY_MIN_PCT = 5

fun batteryTooLow(battery: Battery?): Boolean = false

fun highFrequencyAt(state: AntiTheftState, battery: Battery?, nowMs: Long): Boolean = false
