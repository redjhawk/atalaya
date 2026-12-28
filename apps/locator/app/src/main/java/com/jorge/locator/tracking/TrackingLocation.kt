package com.jorge.locator.tracking

import com.jorge.locator.location.Reading

/**
 * BALANCED and HIGH go to the fused client (Google Play services); NETWORK to the platform network provider; GPS to
 * the platform `gps` provider, only in high-frequency tracking without Play services.
 */
enum class RequestKind { BALANCED, NETWORK, HIGH, GPS }

/** An active location request: never the passive one. [minIntervalMs] null leaves the provider's default. */
data class ActiveRequest(
    val kind: RequestKind,
    val intervalMs: Long,
    val minDistanceM: Double,
    val minIntervalMs: Long? = null,
)

/** An open request or listener; closing twice is harmless. */
fun interface Subscription {
    fun close()
}

/** Where tracking readings come from. Callbacks run on the scope's thread (main on the device). */
interface TrackingLocation {
    fun request(request: ActiveRequest, onReading: (Reading) -> Unit): Subscription

    fun listenPassive(onReading: (Reading) -> Unit): Subscription
}
