package com.jorge.locator.enrolment

import android.app.Activity
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import com.jorge.locator.LocatorApplication

/**
 * The enrolment actions, run by the operator from `adb shell am broadcast`. The manifest protects this receiver with
 * `android.permission.DUMP`, which the shell and root hold and no installed app can obtain, so only someone with
 * `adb` or root on the device can enrol it. The outcome comes back as the broadcast's result code and data.
 */
class EnrolmentReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val app = context.applicationContext as LocatorApplication
        val enrolment = app.enrolment
        val result = when (intent.action) {
            ACTION_PROVISION_API -> enrolment.provisionApi(intent.getStringExtra(EXTRA_URL).orEmpty())
            ACTION_GENERATE_KEY -> enrolment.generateKey(intent.getBooleanExtra(EXTRA_REPLACE, false))
            ACTION_IMPORT_CERTIFICATE -> enrolment.importCertificate(intent.getStringExtra(EXTRA_CERTIFICATE).orEmpty())
            else -> EnrolmentResult.Refused("Acción desconocida: ${intent.action}")
        }
        if (result is EnrolmentResult.Done) app.enrolmentChanged()
        if (isOrderedBroadcast) {
            resultCode = if (result is EnrolmentResult.Done) Activity.RESULT_OK else Activity.RESULT_CANCELED
            resultData = result.message
        }
    }

    companion object {
        const val ACTION_PROVISION_API = "com.jorge.locator.action.PROVISION_API"
        const val ACTION_GENERATE_KEY = "com.jorge.locator.action.GENERATE_KEY"
        const val ACTION_IMPORT_CERTIFICATE = "com.jorge.locator.action.IMPORT_CERTIFICATE"
        const val EXTRA_URL = "url"
        const val EXTRA_REPLACE = "replace"
        const val EXTRA_CERTIFICATE = "certificate"
    }
}
