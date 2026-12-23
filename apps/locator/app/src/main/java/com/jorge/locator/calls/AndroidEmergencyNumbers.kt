package com.jorge.locator.calls

import android.telephony.PhoneNumberUtils

/** The emergency numbers of the SIM and country now; `112` and `911` when the platform refuses to say. */
class AndroidEmergencyNumbers : EmergencyNumbers {
    @Suppress("DEPRECATION")
    override fun isEmergency(number: String): Boolean = try {
        PhoneNumberUtils.isEmergencyNumber(number)
    } catch (e: SecurityException) {
        number.filter { it.isDigit() } in FALLBACK
    }

    private companion object {
        val FALLBACK = setOf("112", "911")
    }
}
