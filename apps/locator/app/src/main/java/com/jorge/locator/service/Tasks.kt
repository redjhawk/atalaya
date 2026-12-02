package com.jorge.locator.service

import android.location.Location
import com.google.android.gms.tasks.CancellationTokenSource
import com.google.android.gms.tasks.Task
import com.jorge.locator.location.Reading
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException

/** Awaits a Play services task: its result (may be null), its exception, or null when cancelled. */
internal suspend fun <T> Task<T>.awaitResult(cancel: CancellationTokenSource? = null): T? =
    suspendCancellableCoroutine { cont ->
        cont.invokeOnCancellation { cancel?.cancel() }
        addOnCompleteListener { task ->
            when {
                task.isCanceled -> cont.resume(null)
                task.isSuccessful -> cont.resume(task.result)
                else -> cont.resumeWithException(task.exception ?: IllegalStateException("task failed"))
            }
        }
    }

/** An Android location as a reading; the provider is `gps`, `network` or `fused`. */
internal fun Location.toReading(): Reading = Reading(
    lat = latitude,
    lon = longitude,
    acc = accuracy.toDouble(),
    prov = when (provider) {
        "gps" -> "gps"
        "network" -> "network"
        else -> "fused"
    },
    timeMs = time,
)

/** An Android location as a tracking reading: the provider kept as is, accuracy -1 when missing. */
internal fun Location.toRawReading(): Reading = Reading(
    lat = latitude,
    lon = longitude,
    acc = if (hasAccuracy()) accuracy.toDouble() else -1.0,
    prov = provider.orEmpty(),
    timeMs = time,
)
