package com.jorge.locator.alerts

import android.app.Activity
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.telephony.SmsManager
import androidx.core.content.ContextCompat
import com.jorge.locator.location.Clock
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicReference

private const val ACTION_SMS_SENT = "com.jorge.locator.action.ALERT_SMS_SENT"
private const val SENT_TIMEOUT_S = 60L

/** Sends with [SmsManager], in parts when needed; `Sent` only when the network accepted every part (TS-ANTIALERT-023). */
class AndroidSmsSender(private val context: Context, private val clock: Clock) : SmsSender {
    private val sequence = AtomicInteger()

    override fun send(number: String, text: String): SendOutcome {
        val manager = context.getSystemService(SmsManager::class.java) ?: return SendOutcome.Failed(Reason.ERROR)
        val parts = manager.divideMessage(text)
        val action = "$ACTION_SMS_SENT.${sequence.incrementAndGet()}"
        val left = CountDownLatch(parts.size)
        val failure = AtomicReference<Reason?>(null)
        val receiver = object : BroadcastReceiver() {
            override fun onReceive(context: Context, intent: Intent) {
                if (resultCode != Activity.RESULT_OK) failure.compareAndSet(null, reasonOf(resultCode))
                left.countDown()
            }
        }
        ContextCompat.registerReceiver(context, receiver, IntentFilter(action), ContextCompat.RECEIVER_NOT_EXPORTED)
        try {
            val sent = ArrayList(
                parts.indices.map { i ->
                    PendingIntent.getBroadcast(
                        context,
                        i,
                        Intent(action).setPackage(context.packageName),
                        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_ONE_SHOT,
                    )
                },
            )
            manager.sendMultipartTextMessage(number, null, parts, sent, null)
            if (!left.await(SENT_TIMEOUT_S, TimeUnit.SECONDS)) return SendOutcome.Failed(Reason.ERROR)
            val reason = failure.get() ?: return SendOutcome.Sent(clock.nowMs())
            return SendOutcome.Failed(reason)
        } catch (e: SecurityException) {
            return SendOutcome.Failed(Reason.NO_PERMISSION)
        } catch (e: IllegalArgumentException) {
            return SendOutcome.Failed(Reason.ERROR)
        } finally {
            context.unregisterReceiver(receiver)
        }
    }

    private fun reasonOf(code: Int): Reason = when (code) {
        SmsManager.RESULT_ERROR_NO_SERVICE -> Reason.NO_SERVICE
        SmsManager.RESULT_ERROR_RADIO_OFF -> Reason.RADIO_OFF
        else -> Reason.ERROR
    }
}
