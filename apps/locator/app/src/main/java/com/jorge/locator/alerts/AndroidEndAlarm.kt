package com.jorge.locator.alerts

import android.app.AlarmManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import com.jorge.locator.LocatorApplication
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch

const val ACTION_ALERT_END = "com.jorge.locator.action.ALERT_END"

/** The exact alarm of the activation end, delivered to [EndReceiver] (TS-ANTIALERT-021). */
class AndroidEndAlarm(private val context: Context) : EndAlarm {
    private val alarms = context.getSystemService(AlarmManager::class.java)

    private val pending: PendingIntent
        get() = PendingIntent.getBroadcast(
            context,
            0,
            Intent(context, EndReceiver::class.java).setAction(ACTION_ALERT_END),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )

    override fun arm(atMs: Long) {
        if (alarms.canScheduleExactAlarms()) {
            alarms.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, atMs, pending)
        } else {
            alarms.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, atMs, pending)
        }
    }

    override fun cancel() = alarms.cancel(pending)
}

/** The end alarm runs the end alert, with or without the service. */
class EndReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val app = context.applicationContext as LocatorApplication
        val done = goAsync()
        CoroutineScope(SupervisorJob() + Dispatchers.IO).launch {
            try {
                app.alerts.onEndDue()
            } finally {
                done.finish()
            }
        }
    }
}
