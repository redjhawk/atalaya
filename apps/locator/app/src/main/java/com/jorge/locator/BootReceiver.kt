package com.jorge.locator

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import com.jorge.locator.foreground.LocationServiceCore

/** Starts the location service at boot, only when it may run idle, so a boot without permissions posts nothing. */
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != Intent.ACTION_BOOT_COMPLETED) return
        if (!LocationServiceCore.canRunIdle(ServicePermissions(context))) return
        context.startForegroundService(
            Intent(context, LocationService::class.java).setAction(LocationServiceCore.ACTION_BOOT),
        )
    }
}
