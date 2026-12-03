package com.jorge.locator.tracking

import com.jorge.locator.location.TrackingState

/** The state a sample reports, by priority: no location permission, reduced tracking, still, moving. */
fun trackingStateOf(location: Boolean, reduced: Boolean, stillSince: Long?): TrackingState = when {
    !location -> TrackingState(TrackingState.NO_PERMISSION)
    reduced -> TrackingState(TrackingState.REDUCED)
    stillSince != null -> TrackingState(TrackingState.STILL, stillSince)
    else -> TrackingState(TrackingState.MOVING)
}
