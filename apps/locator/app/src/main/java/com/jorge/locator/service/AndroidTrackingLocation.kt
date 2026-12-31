package com.jorge.locator.service

import android.Manifest.permission.ACCESS_COARSE_LOCATION
import android.Manifest.permission.ACCESS_FINE_LOCATION
import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.PackageManager.PERMISSION_GRANTED
import android.location.LocationListener
import android.location.LocationManager
import com.google.android.gms.location.LocationServices
import com.google.android.gms.location.Priority
import com.jorge.locator.location.Reading
import com.jorge.locator.tracking.ActiveRequest
import com.jorge.locator.tracking.RequestKind
import com.jorge.locator.tracking.Subscription
import com.jorge.locator.tracking.TrackingLocation
import android.location.LocationRequest as PlatformRequest
import com.google.android.gms.location.LocationListener as FusedListener
import com.google.android.gms.location.LocationRequest as FusedRequest

/** Tracking readings: balanced and high from the fused client; network and passive from `LocationManager`. */
@SuppressLint("MissingPermission")
class AndroidTrackingLocation(private val context: Context, private val playServices: Boolean) : TrackingLocation {
    private val manager = context.getSystemService(LocationManager::class.java)
    private val fused by lazy { LocationServices.getFusedLocationProviderClient(context) }

    override fun request(request: ActiveRequest, onReading: (Reading) -> Unit): Subscription {
        return guarded {
            if (request.kind in FUSED_KINDS && playServices) {
                val listener = FusedListener { onReading(it.toRawReading()) }
                fused.requestLocationUpdates(request.toFusedRequest(), context.mainExecutor, listener)
                Subscription { fused.removeLocationUpdates(listener) }
            } else {
                val listener = LocationListener { onReading(it.toRawReading()) }
                val platformRequest = PlatformRequest.Builder(request.intervalMs)
                    .setMinUpdateDistanceMeters(request.minDistanceM.toFloat())
                    .setQuality(platformQualityOf(request.kind))
                    .apply { request.minIntervalMs?.let { setMinUpdateIntervalMillis(it) } }
                    .build()
                manager.requestLocationUpdates(
                    platformProviderOf(request.kind),
                    platformRequest,
                    context.mainExecutor,
                    listener,
                )
                Subscription { manager.removeUpdates(listener) }
            }
        }
    }

    override fun listenPassive(onReading: (Reading) -> Unit): Subscription {
        val listener = LocationListener { onReading(it.toRawReading()) }
        return guarded {
            manager.requestLocationUpdates(
                LocationManager.PASSIVE_PROVIDER,
                PlatformRequest.Builder(0).build(),
                context.mainExecutor,
                listener,
            )
            Subscription { manager.removeUpdates(listener) }
        }
    }

    /** Runs [open] when location is granted; otherwise, or when Android refuses, a subscription that delivers nothing. */
    private fun guarded(open: () -> Subscription): Subscription {
        if (!hasLocation()) return Subscription { }
        return try {
            open()
        } catch (e: SecurityException) {
            Subscription { }
        } catch (e: IllegalArgumentException) {
            Subscription { }
        }
    }

    private fun hasLocation(): Boolean =
        context.checkSelfPermission(ACCESS_FINE_LOCATION) == PERMISSION_GRANTED ||
            context.checkSelfPermission(ACCESS_COARSE_LOCATION) == PERMISSION_GRANTED
}

private val FUSED_KINDS = setOf(RequestKind.BALANCED, RequestKind.HIGH)

/** The platform provider of a request that does not go to the fused client: `gps` only for `GPS`. */
internal fun platformProviderOf(kind: RequestKind): String =
    if (kind == RequestKind.GPS) LocationManager.GPS_PROVIDER else LocationManager.NETWORK_PROVIDER

/** The platform quality of a request that does not go to the fused client: high accuracy only for `GPS`. */
internal fun platformQualityOf(kind: RequestKind): Int =
    if (kind == RequestKind.GPS) PlatformRequest.QUALITY_HIGH_ACCURACY else PlatformRequest.QUALITY_BALANCED_POWER_ACCURACY

/** The fused request for an [ActiveRequest]: high accuracy for `HIGH`, balanced power otherwise. */
internal fun ActiveRequest.toFusedRequest(): FusedRequest =
    FusedRequest.Builder(
        if (kind == RequestKind.HIGH) Priority.PRIORITY_HIGH_ACCURACY else Priority.PRIORITY_BALANCED_POWER_ACCURACY,
        intervalMs,
    )
        .setMinUpdateDistanceMeters(minDistanceM.toFloat())
        .setWaitForAccurateLocation(false)
        .apply { minIntervalMs?.let { setMinUpdateIntervalMillis(it) } }
        .build()
