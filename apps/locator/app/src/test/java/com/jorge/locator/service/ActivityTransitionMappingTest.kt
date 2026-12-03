package com.jorge.locator.service

import com.google.android.gms.location.ActivityTransition
import com.google.android.gms.location.DetectedActivity
import com.jorge.locator.tracking.Activity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ActivityTransitionMappingTest {
    @Test
    fun `TC-180 leaving STILL maps to a movement and entering an activity maps to that activity`() {
        val mapped = listOf(
            toActivity(DetectedActivity.STILL, ActivityTransition.ACTIVITY_TRANSITION_EXIT),
            toActivity(DetectedActivity.STILL, ActivityTransition.ACTIVITY_TRANSITION_ENTER),
            toActivity(DetectedActivity.WALKING, ActivityTransition.ACTIVITY_TRANSITION_ENTER),
            toActivity(DetectedActivity.IN_VEHICLE, ActivityTransition.ACTIVITY_TRANSITION_ENTER),
        )

        assertEquals(listOf(Activity.UNKNOWN, Activity.STILL, Activity.WALKING, Activity.IN_VEHICLE), mapped)
    }

    @Test
    fun `TC-180 the registered transitions include leaving STILL`() {
        val registered = ACTIVITY_TRANSITIONS.map { it.activityType to it.transitionType }

        assertTrue(registered.contains(DetectedActivity.STILL to ActivityTransition.ACTIVITY_TRANSITION_EXIT))
    }
}
