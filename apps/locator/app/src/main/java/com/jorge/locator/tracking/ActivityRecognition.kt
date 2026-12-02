package com.jorge.locator.tracking

enum class Activity { STILL, WALKING, RUNNING, ON_BICYCLE, IN_VEHICLE, UNKNOWN }

interface ActivityRecognition {
    /** Starts reporting activities to [onActivity]; false when it cannot (no permission, no Play services, error). */
    fun start(onActivity: (Activity) -> Unit): Boolean

    fun stop()
}
