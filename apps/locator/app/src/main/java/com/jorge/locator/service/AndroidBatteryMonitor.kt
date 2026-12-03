package com.jorge.locator.service

import android.content.Context
import com.jorge.locator.location.Battery
import com.jorge.locator.tracking.BatteryMonitor

/** The battery as Android reports it (#85). Not implemented yet: reports nothing. */
class AndroidBatteryMonitor(@Suppress("unused") private val context: Context) : BatteryMonitor {
    override fun start(onChange: (Battery?) -> Unit): Battery? = null

    override fun stop() = Unit
}
