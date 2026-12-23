package com.jorge.locator.kiosk

import android.app.AlarmManager
import android.app.PendingIntent
import android.content.ActivityNotFoundException
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.provider.Settings
import com.jorge.locator.LocatorApplication
import java.time.ZoneId

/** The device zone as Android sets it, read at each call. */
object SystemZone : DeviceZone {
    override fun zone(): ZoneId = ZoneId.systemDefault()
}

/** Shows the kiosk with [ClockLockActivity]; needs the overlay permission to start it from the background. */
class AndroidKioskSurface(private val context: Context) : KioskSurface {
    override val isInFront: Boolean
        get() = ClockLockActivity.inFront

    override val exists: Boolean
        get() = ClockLockActivity.exists

    override fun show(): Boolean {
        if (!Settings.canDrawOverlays(context)) return false
        return try {
            context.startActivity(Intent(context, ClockLockActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            true
        } catch (e: SecurityException) {
            false
        } catch (e: ActivityNotFoundException) {
            false
        }
    }

    override fun hide() = ClockLockActivity.finishIfShown()
}

/** The change alarm, delivered to [KioskReceiver]. */
class AndroidChangeAlarm(private val context: Context) : ChangeAlarm {
    private val alarms = context.getSystemService(AlarmManager::class.java)

    private val pending: PendingIntent
        get() = PendingIntent.getBroadcast(
            context,
            0,
            Intent(context, KioskReceiver::class.java).setAction(ACTION_KIOSK_CHANGE),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )

    override fun canScheduleExact(): Boolean = alarms.canScheduleExactAlarms()

    override fun arm(atMs: Long, exact: Boolean) {
        if (exact) {
            alarms.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, atMs, pending)
        } else {
            alarms.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, atMs, pending)
        }
    }

    override fun cancel() = alarms.cancel(pending)
}

/** The change alarm and the time and zone broadcasts re-evaluate the kiosk, with or without the service. */
class KioskReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        (context.applicationContext as LocatorApplication).kioskController.reevaluate()
    }
}

const val ACTION_KIOSK_CHANGE = "com.jorge.locator.action.KIOSK_CHANGE"
