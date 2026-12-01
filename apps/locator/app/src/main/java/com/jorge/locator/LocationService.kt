package com.jorge.locator

import android.Manifest
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Service
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import com.google.android.gms.common.ConnectionResult
import com.google.android.gms.common.GoogleApiAvailability
import com.jorge.locator.location.LastFixCache
import com.jorge.locator.location.OneShot
import com.jorge.locator.location.WallClock
import com.jorge.locator.service.AndroidDeviceState
import com.jorge.locator.service.PlatformLocationSource
import com.jorge.locator.service.PlayServicesLocationSource
import com.jorge.locator.service.hasLocationPermission
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Foreground service that runs one one-shot per start and writes `files/last.json`. */
class LocationService : Service() {
    private lateinit var scope: CoroutineScope
    private lateinit var oneShot: OneShot

    override fun onCreate() {
        super.onCreate()
        scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
        val playServices = GoogleApiAvailability.getInstance().isGooglePlayServicesAvailable(this)
        val source = if (playServices == ConnectionResult.SUCCESS) {
            PlayServicesLocationSource(this)
        } else {
            PlatformLocationSource(this)
        }
        oneShot = OneShot(
            source,
            AndroidDeviceState(this),
            LastFixCache(filesDir),
            WallClock,
            scope,
            onReport = (application as LocatorApplication).sender::enqueue,
        )
        getSystemService(NotificationManager::class.java).createNotificationChannel(
            NotificationChannel(CHANNEL_ID, CHANNEL_NAME, NotificationManager.IMPORTANCE_LOW),
        )
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        startForegroundCompat()
        val job = oneShot.request()
        scope.launch {
            try {
                job.join()
            } finally {
                withContext(Dispatchers.Main) {
                    stopForeground(STOP_FOREGROUND_REMOVE)
                    stopSelfResult(startId)
                }
            }
        }
        return START_NOT_STICKY
    }

    override fun onDestroy() {
        scope.cancel()
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    private fun startForegroundCompat() {
        val notification = Notification.Builder(this, CHANNEL_ID)
            .setContentTitle(TITLE)
            .setContentText(TEXT)
            .setSmallIcon(android.R.drawable.ic_menu_mylocation)
            .setOngoing(true)
            .build()
        val type = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE && !hasLocationPermission()) {
            ServiceInfo.FOREGROUND_SERVICE_TYPE_SHORT_SERVICE
        } else {
            ServiceInfo.FOREGROUND_SERVICE_TYPE_LOCATION
        }
        startForeground(NOTIFICATION_ID, notification, type)
    }

    private companion object {
        const val CHANNEL_ID = "oneshot"
        const val CHANNEL_NAME = "Ubicación"
        const val TITLE = "Atalaya Locator"
        const val TEXT = "Obteniendo la ubicación"
        const val NOTIFICATION_ID = 1
    }
}
