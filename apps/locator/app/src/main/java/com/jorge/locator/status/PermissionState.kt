package com.jorge.locator.status

import android.Manifest.permission.POST_NOTIFICATIONS
import android.content.Context
import android.content.pm.PackageManager.PERMISSION_GRANTED
import android.os.Build
import androidx.core.app.NotificationManagerCompat

interface PermissionState {
    fun isGranted(permission: String): Boolean
}

class AndroidPermissionState(private val context: Context) : PermissionState {
    override fun isGranted(permission: String): Boolean =
        if (permission == POST_NOTIFICATIONS && Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) {
            NotificationManagerCompat.from(context).areNotificationsEnabled()
        } else {
            context.checkSelfPermission(permission) == PERMISSION_GRANTED
        }
}
