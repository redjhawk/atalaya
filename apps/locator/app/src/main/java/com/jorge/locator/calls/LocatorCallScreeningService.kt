package com.jorge.locator.calls

import android.telecom.Call
import android.telecom.CallScreeningService
import android.telecom.PhoneAccount
import com.jorge.locator.LocatorApplication

/** The value of `PRESENTATION_ALLOWED` of the platform's call presentation modes. */
private const val PRESENTATION_ALLOWED = 1

/** Answers Telecom for each call with the verdict of the process-wide [CallScreener]. */
class LocatorCallScreeningService : CallScreeningService() {
    override fun onScreenCall(details: Call.Details) {
        val verdict = verdictFor(details)
        val response = if (verdict == CallVerdict.BLOCK) {
            CallResponse.Builder()
                .setDisallowCall(true)
                .setRejectCall(true)
                .setSkipNotification(true)
                .build()
        } else {
            CallResponse.Builder().build()
        }
        respondToCall(details, response)
    }

    private fun verdictFor(details: Call.Details): CallVerdict {
        val direction = when (details.callDirection) {
            Call.Details.DIRECTION_OUTGOING -> CallDirection.OUTGOING
            Call.Details.DIRECTION_INCOMING -> CallDirection.INCOMING
            else -> return CallVerdict.ALLOW
        }
        val handle = details.handle
        if (handle != null && handle.scheme != PhoneAccount.SCHEME_TEL) return CallVerdict.ALLOW
        val hidden = handle == null ||
            (direction == CallDirection.INCOMING && details.handlePresentation != PRESENTATION_ALLOWED)
        val number = if (hidden) null else handle?.schemeSpecificPart
        return (application as LocatorApplication).callScreener.decide(direction, number)
    }
}
