package com.jorge.locator.service

import android.content.Context
import com.jorge.locator.tracking.Activity
import com.jorge.locator.tracking.ActivityRecognition

/** Activity transitions from Google Play services. Not implemented yet (#83): never available. */
@Suppress("UnusedPrivateProperty", "unused")
class PlayServicesActivityRecognition(private val context: Context) : ActivityRecognition {
    override fun start(onActivity: (Activity) -> Unit): Boolean = false

    override fun stop() {
        // Not implemented yet.
    }
}

/** Used without Google Play services: no activity is ever reported. */
object UnavailableActivityRecognition : ActivityRecognition {
    override fun start(onActivity: (Activity) -> Unit): Boolean = false

    override fun stop() {
        // Nothing to stop.
    }
}
