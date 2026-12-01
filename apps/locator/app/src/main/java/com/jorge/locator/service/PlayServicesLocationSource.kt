package com.jorge.locator.service

import android.Manifest
import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.PackageManager
import com.google.android.gms.location.CurrentLocationRequest
import com.google.android.gms.location.LocationServices
import com.google.android.gms.location.Priority
import com.google.android.gms.tasks.CancellationTokenSource
import com.jorge.locator.location.LocationSource
import com.jorge.locator.location.OneShot
import com.jorge.locator.location.Reading

/** Location source backed by the Play services fused location provider. */
@SuppressLint("MissingPermission")
class PlayServicesLocationSource(private val context: Context) : LocationSource {
    private val client = LocationServices.getFusedLocationProviderClient(context)

    override suspend fun highAccuracy(): Reading? = current(Priority.PRIORITY_HIGH_ACCURACY)

    override suspend fun network(): Reading? = current(Priority.PRIORITY_BALANCED_POWER_ACCURACY)

    override suspend fun lastKnown(): Reading? {
        if (!context.hasLocationPermission()) return null
        return client.lastLocation.awaitResult()?.toReading()
    }

    private suspend fun current(priority: Int): Reading? {
        if (!context.hasLocationPermission()) return null
        val request = CurrentLocationRequest.Builder()
            .setPriority(priority)
            .setDurationMillis(OneShot.TIME_LIMIT_MS)
            .build()
        val token = CancellationTokenSource()
        return client.getCurrentLocation(request, token.token).awaitResult(token)?.toReading()
    }
}

internal fun Context.hasLocationPermission(): Boolean =
    listOf(Manifest.permission.ACCESS_FINE_LOCATION, Manifest.permission.ACCESS_COARSE_LOCATION)
        .any { checkSelfPermission(it) == PackageManager.PERMISSION_GRANTED }
