package com.jorge.locator.service

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.BatteryManager
import com.jorge.locator.location.Battery
import com.jorge.locator.tracking.BatteryMonitor

/** The battery as Android reports it, through a receiver for `ACTION_BATTERY_CHANGED` registered while started. */
class AndroidBatteryMonitor(private val context: Context) : BatteryMonitor {
    private var receiver: BroadcastReceiver? = null

    override fun start(onChange: (Battery?) -> Unit): Battery? {
        stop()
        val next = object : BroadcastReceiver() {
            override fun onReceive(context: Context, intent: Intent) = onChange(intent.toBattery())
        }
        receiver = next
        return try {
            context.registerReceiver(next, IntentFilter(Intent.ACTION_BATTERY_CHANGED))?.toBattery()
        } catch (e: RuntimeException) {
            null
        }
    }

    override fun stop() {
        val current = receiver ?: return
        receiver = null
        try {
            context.unregisterReceiver(current)
        } catch (e: IllegalArgumentException) {
            // Not registered: nothing to undo.
        }
    }
}

private fun Intent.toBattery(): Battery? = batteryOf(
    getIntExtra(BatteryManager.EXTRA_LEVEL, -1),
    getIntExtra(BatteryManager.EXTRA_SCALE, -1),
    getIntExtra(BatteryManager.EXTRA_PLUGGED, 0),
)

/** Percent and charging from the battery extras; `null` when the level or scale is invalid. */
internal fun batteryOf(level: Int, scale: Int, plugged: Int): Battery? =
    if (level < 0 || scale <= 0) null else Battery(level * 100 / scale, plugged != 0)
