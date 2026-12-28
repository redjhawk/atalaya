package com.jorge.locator.alerts

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.net.Uri
import android.provider.Settings
import android.telecom.TelecomManager
import com.jorge.locator.location.Clock

/** Places and ends the alert calls through [TelecomManager] (TS-ANTIALERT-024). */
class AndroidDialer(private val context: Context, private val clock: Clock) : Dialer {
    private val telecom: TelecomManager?
        get() = context.getSystemService(TelecomManager::class.java)

    override fun dial(number: String): DialOutcome {
        if (airplaneMode()) return DialOutcome.Failed(Reason.RADIO_OFF)
        val manager = telecom ?: return DialOutcome.Failed(Reason.NO_SERVICE)
        return try {
            val start = clock.nowMs()
            manager.placeCall(Uri.fromParts("tel", number, null), null)
            DialOutcome.Dialing(start)
        } catch (e: SecurityException) {
            DialOutcome.Failed(Reason.NO_PERMISSION)
        } catch (e: UnsupportedOperationException) {
            DialOutcome.Failed(Reason.NO_SERVICE)
        } catch (e: RuntimeException) {
            DialOutcome.Failed(Reason.ERROR)
        }
    }

    /** Without `ANSWER_PHONE_CALLS` the call is left up; the engine still reports it `done`. */
    @Suppress("DEPRECATION")
    override fun hangUp() {
        val granted = context.checkSelfPermission(Manifest.permission.ANSWER_PHONE_CALLS) ==
            PackageManager.PERMISSION_GRANTED
        if (granted) telecom?.endCall()
    }

    private fun airplaneMode(): Boolean =
        Settings.Global.getInt(context.contentResolver, Settings.Global.AIRPLANE_MODE_ON, 0) != 0
}
