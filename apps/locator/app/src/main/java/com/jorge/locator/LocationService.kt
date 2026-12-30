package com.jorge.locator

import android.Manifest.permission.POST_NOTIFICATIONS
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import com.google.android.gms.common.ConnectionResult
import com.google.android.gms.common.GoogleApiAvailability
import com.jorge.locator.commands.CommandExecutor
import com.jorge.locator.contacts.ContactObserver
import com.jorge.locator.foreground.AfterKill
import com.jorge.locator.foreground.ForegroundType
import com.jorge.locator.foreground.LocationServiceCore
import com.jorge.locator.foreground.NotificationSurface
import com.jorge.locator.foreground.ServiceNotification
import com.jorge.locator.foreground.StartIntent
import com.jorge.locator.location.LastFixCache
import com.jorge.locator.location.WallClock
import com.jorge.locator.service.AndroidBatteryMonitor
import com.jorge.locator.service.AndroidDeviceState
import com.jorge.locator.service.AndroidTrackingLocation
import com.jorge.locator.service.PlayServicesActivityRecognition
import com.jorge.locator.service.UnavailableActivityRecognition
import com.jorge.locator.service.PlatformLocationSource
import com.jorge.locator.service.PlayServicesLocationSource
import com.jorge.locator.status.AndroidPermissionState
import com.jorge.locator.status.PermissionState
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Always-on location foreground service: a thin Android adapter over [LocationServiceCore]. */
class LocationService : Service() {
    private lateinit var scope: CoroutineScope
    private lateinit var core: LocationServiceCore
    private lateinit var notifications: NotificationManager
    private lateinit var battery: AndroidBatteryMonitor
    private var startedWithIntent = false
    private var inForeground = false
    private var contactObserver: ContactObserver? = null

    override fun onCreate() {
        super.onCreate()
        notifications = getSystemService(NotificationManager::class.java)
        val channel = LocationServiceCore.CHANNEL
        notifications.createNotificationChannel(
            NotificationChannel(channel.id, channel.name, NotificationManager.IMPORTANCE_LOW),
        )
        notifications.deleteNotificationChannel(OLD_CHANNEL_ID)
        scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
        val playServices = GoogleApiAvailability.getInstance().isGooglePlayServicesAvailable(this)
        val withPlayServices = playServices == ConnectionResult.SUCCESS
        val source = if (withPlayServices) {
            PlayServicesLocationSource(this)
        } else {
            PlatformLocationSource(this)
        }
        val app = application as LocatorApplication
        val sender = app.sender
        battery = AndroidBatteryMonitor(this)
        core = LocationServiceCore(
            source,
            AndroidDeviceState(this),
            LastFixCache(filesDir),
            WallClock,
            ServicePermissions(this),
            Surface(),
            scope,
            AndroidTrackingLocation(this, withPlayServices),
            if (withPlayServices) PlayServicesActivityRecognition(this) else UnavailableActivityRecognition,
            withPlayServices,
            battery,
            antiTheft = app.antiTheftTracking,
            onReport = {
                app.noteFix(it.fix)
                sender.enqueue(it)
            },
            onPoint = {
                app.noteFix(it)
                sender.enqueue(it)
            },
        )
        // The command connection lives while the always-on service does.
        app.commands.apply {
            executor = CommandExecutor {
                val request = withContext(Dispatchers.Main) { core.requestFix() }
                request?.await()?.fix != null
            }
            kiosk = app.kiosk
            calls = app.callPolicies
            antiTheft = app.alerts
            antiTheftStatus = app.antiTheftTracking
            start()
        }
        scope.launch(Dispatchers.IO) { app.alerts.onServiceStarted() }
        scope.launch(Dispatchers.IO) { app.kiosk.onServiceStarted() }
        scope.launch(Dispatchers.IO) {
            app.callScreener.expireReturnWindow()
            app.callPolicies.onServiceStarted()
        }
        app.contactSync.serviceStarted()
        contactObserver = ContactObserver(this) { app.contactSync.agendaChanged() }.also { it.register() }
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        // The dismissal arrives through a plain startService, which carries no foreground contract.
        startedWithIntent = intent != null && intent.action != LocationServiceCore.ACTION_DISMISSED
        val start = intent?.let { StartIntent(it.action, it.extras?.keySet().orEmpty()) }
        return when (core.onStart(start)) {
            AfterKill.RESTART -> START_STICKY
            AfterKill.DO_NOT_RESTART -> START_NOT_STICKY
        }
    }

    override fun onDestroy() {
        (application as LocatorApplication).commands.apply {
            stop()
            executor = null
            kiosk = null
            calls = null
            antiTheft = null
            antiTheftStatus = null
        }
        (application as LocatorApplication).antiTheftTracking.stop()
        contactObserver?.unregister()
        contactObserver = null
        battery.stop()
        scope.cancel()
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    private inner class Surface : NotificationSurface {
        override fun startForeground(notification: ServiceNotification, type: ForegroundType) {
            try {
                startForeground(notification.id, build(notification), type.toServiceInfo())
                inForeground = true
            } catch (e: SecurityException) {
                stopSelf()
            } catch (e: IllegalStateException) {
                stopSelf()
            }
        }

        override fun show(notification: ServiceNotification) {
            notifications.notify(notification.id, build(notification))
        }

        override fun stop() {
            if (startedWithIntent && !inForeground) satisfyForegroundContract()
            stopForeground(STOP_FOREGROUND_REMOVE)
            inForeground = false
            stopSelf()
        }
    }

    /** A service started with `startForegroundService` must call `startForeground`, or Android crashes the app. */
    private fun satisfyForegroundContract() {
        val idle = ServiceNotification(
            LocationServiceCore.NOTIFICATION_ID,
            LocationServiceCore.CHANNEL,
            LocationServiceCore.IDLE_TEXT,
        )
        try {
            startForeground(idle.id, build(idle), ForegroundType.SHORT_SERVICE.toServiceInfo())
        } catch (e: SecurityException) {
            // Nothing else to do: the service stops right after.
        } catch (e: IllegalStateException) {
            // Nothing else to do: the service stops right after.
        }
    }

    private fun build(notification: ServiceNotification): Notification {
        val dismissed = PendingIntent.getService(
            this,
            0,
            Intent(this, LocationService::class.java).setAction(LocationServiceCore.ACTION_DISMISSED),
            PendingIntent.FLAG_IMMUTABLE,
        )
        return Notification.Builder(this, notification.channel.id)
            .setContentTitle(notification.text)
            .setSmallIcon(android.R.drawable.ic_menu_mylocation)
            .setShowWhen(notification.showsTime)
            .setOnlyAlertOnce(true)
            .setOngoing(true)
            .setForegroundServiceBehavior(Notification.FOREGROUND_SERVICE_IMMEDIATE)
            .setDeleteIntent(dismissed)
            .build()
    }

    private fun ForegroundType.toServiceInfo(): Int = when {
        this == ForegroundType.SHORT_SERVICE && Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE ->
            ServiceInfo.FOREGROUND_SERVICE_TYPE_SHORT_SERVICE
        else -> ServiceInfo.FOREGROUND_SERVICE_TYPE_LOCATION
    }

    private companion object {
        const val OLD_CHANNEL_ID = "oneshot"
    }
}

/** Permissions as the service needs them: notifications count only when the app and its channel can show them. */
internal class ServicePermissions(private val context: Context) : PermissionState {
    private val android = AndroidPermissionState(context)

    override fun isGranted(permission: String): Boolean {
        if (!android.isGranted(permission)) return false
        if (permission != POST_NOTIFICATIONS) return true
        val manager = context.getSystemService(NotificationManager::class.java)
        val channel = manager.getNotificationChannel(LocationServiceCore.CHANNEL.id)
        return manager.areNotificationsEnabled() &&
            (channel == null || channel.importance != NotificationManager.IMPORTANCE_NONE)
    }
}
