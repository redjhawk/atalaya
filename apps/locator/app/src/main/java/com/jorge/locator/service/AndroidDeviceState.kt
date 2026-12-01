package com.jorge.locator.service

import android.annotation.SuppressLint
import android.content.Context
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.os.BatteryManager
import android.telephony.TelephonyManager
import com.jorge.locator.location.Battery
import com.jorge.locator.location.DeviceState
import com.jorge.locator.location.Network

/** Battery and network type/signal. Never reads WiFi names, cell identity or operator. */
class AndroidDeviceState(private val context: Context) : DeviceState {
    override fun battery(): Battery {
        val manager = context.getSystemService(BatteryManager::class.java)
        return Battery(
            level = manager.getIntProperty(BatteryManager.BATTERY_PROPERTY_CAPACITY),
            charging = manager.isCharging,
        )
    }

    @SuppressLint("MissingPermission")
    override fun network(): Network {
        val connectivity = context.getSystemService(ConnectivityManager::class.java)
        val capabilities = connectivity.getNetworkCapabilities(connectivity.activeNetwork)
            ?: return Network(Network.NONE)
        return when {
            capabilities.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) -> Network(
                Network.WIFI,
                capabilities.signalStrength.takeIf { it != NetworkCapabilities.SIGNAL_STRENGTH_UNSPECIFIED },
            )
            capabilities.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) -> Network(Network.MOBILE, cellDbm())
            else -> Network(Network.NONE)
        }
    }

    private fun cellDbm(): Int? = runCatching {
        context.getSystemService(TelephonyManager::class.java)
            ?.signalStrength?.cellSignalStrengths?.firstOrNull()?.dbm
    }.getOrNull()
}
