package com.jorge.locator.service

import android.content.Context
import com.jorge.locator.location.Reading
import com.jorge.locator.tracking.ActiveRequest
import com.jorge.locator.tracking.Subscription
import com.jorge.locator.tracking.TrackingLocation

/** Tracking readings from the fused client or `LocationManager`. Not implemented yet (#83): delivers nothing. */
@Suppress("UnusedPrivateProperty", "unused")
class AndroidTrackingLocation(private val context: Context, private val playServices: Boolean) : TrackingLocation {
    override fun request(request: ActiveRequest, onReading: (Reading) -> Unit): Subscription = Subscription { }

    override fun listenPassive(onReading: (Reading) -> Unit): Subscription = Subscription { }
}
