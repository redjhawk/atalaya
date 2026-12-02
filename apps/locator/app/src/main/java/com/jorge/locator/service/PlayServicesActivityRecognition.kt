package com.jorge.locator.service

import android.Manifest.permission.ACTIVITY_RECOGNITION
import android.annotation.SuppressLint
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager.PERMISSION_GRANTED
import androidx.core.content.ContextCompat
import com.google.android.gms.location.ActivityTransition
import com.google.android.gms.location.ActivityTransitionRequest
import com.google.android.gms.location.ActivityTransitionResult
import com.google.android.gms.location.DetectedActivity
import com.jorge.locator.tracking.Activity
import com.jorge.locator.tracking.ActivityRecognition
import com.google.android.gms.location.ActivityRecognition as PlayRecognition

/** Activity transitions from Google Play services, delivered on the main thread. */
@SuppressLint("MissingPermission")
class PlayServicesActivityRecognition(private val context: Context) : ActivityRecognition {
    private var receiver: BroadcastReceiver? = null
    private val pendingIntent: PendingIntent by lazy {
        PendingIntent.getBroadcast(
            context,
            0,
            Intent(ACTION_TRANSITION).setPackage(context.packageName),
            // Mutable: Play services fills in the result extras.
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_MUTABLE,
        )
    }

    override fun start(onActivity: (Activity) -> Unit): Boolean {
        if (context.checkSelfPermission(ACTIVITY_RECOGNITION) != PERMISSION_GRANTED) return false
        val receiver = object : BroadcastReceiver() {
            override fun onReceive(context: Context, intent: Intent) {
                val event = ActivityTransitionResult.extractResult(intent)?.transitionEvents?.lastOrNull() ?: return
                onActivity(toActivity(event.activityType, event.transitionType))
            }
        }
        ContextCompat.registerReceiver(
            context,
            receiver,
            IntentFilter(ACTION_TRANSITION),
            ContextCompat.RECEIVER_NOT_EXPORTED,
        )
        this.receiver = receiver
        return try {
            PlayRecognition.getClient(context)
                .requestActivityTransitionUpdates(ActivityTransitionRequest(TRANSITIONS), pendingIntent)
            true
        } catch (e: SecurityException) {
            unregister()
            false
        }
    }

    override fun stop() {
        if (receiver == null) return
        try {
            PlayRecognition.getClient(context).removeActivityTransitionUpdates(pendingIntent)
        } catch (e: SecurityException) {
            // Nothing was registered with this permission state.
        }
        unregister()
    }

    private fun unregister() {
        val registered = receiver ?: return
        receiver = null
        try {
            context.unregisterReceiver(registered)
        } catch (e: IllegalArgumentException) {
            // Already unregistered.
        }
    }

    private companion object {
        const val ACTION_TRANSITION = "com.jorge.locator.action.ACTIVITY_TRANSITION"

        val ENTERED = listOf(
            DetectedActivity.STILL,
            DetectedActivity.WALKING,
            DetectedActivity.RUNNING,
            DetectedActivity.ON_BICYCLE,
            DetectedActivity.IN_VEHICLE,
        )

        val TRANSITIONS = ENTERED.map { transition(it, ActivityTransition.ACTIVITY_TRANSITION_ENTER) } +
            transition(DetectedActivity.STILL, ActivityTransition.ACTIVITY_TRANSITION_EXIT)

        fun transition(type: Int, transition: Int): ActivityTransition =
            ActivityTransition.Builder().setActivityType(type).setActivityTransition(transition).build()

        /** ENTER `X` is `X`; leaving `STILL` is some movement not yet known. */
        fun toActivity(type: Int, transition: Int): Activity {
            if (transition == ActivityTransition.ACTIVITY_TRANSITION_EXIT) return Activity.UNKNOWN
            return when (type) {
                DetectedActivity.STILL -> Activity.STILL
                DetectedActivity.WALKING -> Activity.WALKING
                DetectedActivity.RUNNING -> Activity.RUNNING
                DetectedActivity.ON_BICYCLE -> Activity.ON_BICYCLE
                DetectedActivity.IN_VEHICLE -> Activity.IN_VEHICLE
                else -> Activity.UNKNOWN
            }
        }
    }
}

/** Used without Google Play services: no activity is ever reported. */
object UnavailableActivityRecognition : ActivityRecognition {
    override fun start(onActivity: (Activity) -> Unit): Boolean = false

    override fun stop() {
        // Nothing to stop.
    }
}
