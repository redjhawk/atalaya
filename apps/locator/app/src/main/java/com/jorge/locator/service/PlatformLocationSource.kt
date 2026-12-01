package com.jorge.locator.service

import android.annotation.SuppressLint
import android.content.Context
import android.location.LocationManager
import android.os.CancellationSignal
import com.jorge.locator.location.LocationSource
import com.jorge.locator.location.Reading
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlin.coroutines.resume

/** Location source backed by the platform LocationManager, for devices without Play services. */
@SuppressLint("MissingPermission")
class PlatformLocationSource(private val context: Context) : LocationSource {
    private val manager = context.getSystemService(LocationManager::class.java)

    override suspend fun highAccuracy(): Reading? = current(LocationManager.GPS_PROVIDER)

    override suspend fun network(): Reading? = current(LocationManager.NETWORK_PROVIDER)

    override suspend fun lastKnown(): Reading? {
        if (!context.hasLocationPermission()) return null
        return listOf(LocationManager.GPS_PROVIDER, LocationManager.NETWORK_PROVIDER)
            .mapNotNull { manager.getLastKnownLocation(it) }
            .maxByOrNull { it.time }
            ?.toReading()
    }

    private suspend fun current(provider: String): Reading? {
        if (!context.hasLocationPermission()) return null
        return suspendCancellableCoroutine { cont ->
            val signal = CancellationSignal()
            cont.invokeOnCancellation { signal.cancel() }
            manager.getCurrentLocation(provider, signal, context.mainExecutor) { location ->
                cont.resume(location?.toReading())
            }
        }
    }
}
