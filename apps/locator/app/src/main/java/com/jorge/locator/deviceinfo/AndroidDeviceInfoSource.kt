package com.jorge.locator.deviceinfo

import android.Manifest
import android.annotation.SuppressLint
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.os.BatteryManager
import android.telephony.SubscriptionManager
import android.telephony.TelephonyManager

/**
 * Reads the phone's state from Android at the moment of the request. A datum whose permission is missing is `null`;
 * nothing is kept.
 */
class AndroidDeviceInfoSource(private val context: Context) : DeviceInfoSource {
    private val telephony get() = context.getSystemService(TelephonyManager::class.java)

    private fun granted(permission: String) =
        context.checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED

    private fun batteryIntent(): Intent? =
        context.registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))

    override fun batteryLevel(): Int? {
        val intent = batteryIntent() ?: return null
        val level = intent.getIntExtra(BatteryManager.EXTRA_LEVEL, -1)
        val scale = intent.getIntExtra(BatteryManager.EXTRA_SCALE, -1)
        return if (level < 0 || scale <= 0) null else level * 100 / scale
    }

    override fun charging(): Boolean? {
        val status = batteryIntent()?.getIntExtra(BatteryManager.EXTRA_STATUS, -1) ?: return null
        if (status < 0) return null
        return status == BatteryManager.BATTERY_STATUS_CHARGING || status == BatteryManager.BATTERY_STATUS_FULL
    }

    override fun networkType(): String? {
        val manager = context.getSystemService(ConnectivityManager::class.java)
        val capabilities = manager.getNetworkCapabilities(manager.activeNetwork) ?: return null
        return when {
            capabilities.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) -> "wifi"
            capabilities.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) -> "mobile"
            else -> null
        }
    }

    @SuppressLint("MissingPermission")
    override fun generation(): String? {
        if (!granted(Manifest.permission.READ_PHONE_STATE)) return null
        return when (telephony.dataNetworkType) {
            TelephonyManager.NETWORK_TYPE_GPRS, TelephonyManager.NETWORK_TYPE_EDGE, TelephonyManager.NETWORK_TYPE_CDMA,
            TelephonyManager.NETWORK_TYPE_1xRTT, TelephonyManager.NETWORK_TYPE_GSM -> "2G"
            TelephonyManager.NETWORK_TYPE_UMTS, TelephonyManager.NETWORK_TYPE_EVDO_0, TelephonyManager.NETWORK_TYPE_EVDO_A,
            TelephonyManager.NETWORK_TYPE_EVDO_B, TelephonyManager.NETWORK_TYPE_HSDPA, TelephonyManager.NETWORK_TYPE_HSUPA,
            TelephonyManager.NETWORK_TYPE_HSPA, TelephonyManager.NETWORK_TYPE_HSPAP, TelephonyManager.NETWORK_TYPE_EHRPD,
            TelephonyManager.NETWORK_TYPE_TD_SCDMA -> "3G"
            TelephonyManager.NETWORK_TYPE_LTE, TelephonyManager.NETWORK_TYPE_IWLAN -> "4G"
            TelephonyManager.NETWORK_TYPE_NR -> "5G"
            else -> null
        }
    }

    override fun operator(): String? = telephony.networkOperatorName?.takeIf { it.isNotBlank() }

    override fun simInserted(): Boolean? = when (telephony.simState) {
        TelephonyManager.SIM_STATE_ABSENT -> false
        TelephonyManager.SIM_STATE_UNKNOWN -> null
        else -> true
    }

    /** Readable only by a privileged app; otherwise Android throws and the datum is left out. */
    @SuppressLint("MissingPermission", "HardwareIds")
    override fun iccid(): String? {
        if (!granted(Manifest.permission.READ_PHONE_STATE)) return null
        val subscriptions = context.getSystemService(SubscriptionManager::class.java)
        return subscriptions.activeSubscriptionInfoList?.firstOrNull()?.iccId?.takeIf { it.isNotBlank() }
    }

    @Suppress("DEPRECATION") // SubscriptionManager.getPhoneNumber needs API 33; minSdk is 31.
    @SuppressLint("MissingPermission", "HardwareIds")
    override fun number(): String? {
        if (!granted(Manifest.permission.READ_PHONE_NUMBERS)) return null
        return telephony.line1Number?.takeIf { it.isNotBlank() }
    }

    /** Readable only by a privileged app; otherwise Android throws and the datum is left out. */
    @SuppressLint("MissingPermission", "HardwareIds")
    override fun imei(): String? {
        if (!granted(Manifest.permission.READ_PHONE_STATE)) return null
        return telephony.imei?.takeIf { it.isNotBlank() }
    }
}
