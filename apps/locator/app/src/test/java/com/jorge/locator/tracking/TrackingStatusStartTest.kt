package com.jorge.locator.tracking

import android.Manifest.permission.POST_NOTIFICATIONS
import com.jorge.locator.foreground.BOOT
import com.jorge.locator.foreground.SHELL
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Test

class TrackingStatusStartTest : TrackingTestBase() {
    @Test
    fun `TC-266 every start sends exactly one moving sample with the battery and a client id`() {
        val outcomes = START_EVENTS.map { (name, intent) ->
            run {
                val d = device()
                d.startRun(intent)
                val samples = d.serverSamples()
                name to samples.map {
                    listOf(
                        d.trackingOf(it),
                        it.getValue("battery").jsonObject.getValue("level").jsonPrimitive.int,
                        it.getValue("id").jsonPrimitive.content.isNotEmpty(),
                    )
                }
            }
        }

        assertEquals(START_EVENTS.map { (name, _) -> name to listOf(listOf(MOV, 72, true)) }, outcomes)
    }

    @Test
    fun `TC-266 a start with low battery sends a reduced sample`() {
        val outcomes = START_EVENTS.map { (name, intent) ->
            run {
                val d = device()
                d.startRun(intent, level = 10)
                name to d.serverTrackings()
            }
        }

        assertEquals(START_EVENTS.map { (name, _) -> name to listOf(RED) }, outcomes)
    }

    @Test
    fun `TC-272 the shell one-shot without location reports no_permission over low battery`() {
        val outcome = run {
            val d = device(permissions = arrayOf(POST_NOTIFICATIONS))
            d.withoutPermissionRun(SHELL)
            d.serverSamples().map {
                d.trackingOf(it) to it.getValue("battery").jsonObject.getValue("level").jsonPrimitive.int
            }
        }

        assertEquals(listOf(NOP to 10), outcome)
    }

    @Test
    fun `TC-272 boot and restart without location send no batch`() {
        val outcomes = listOf(BOOT, null).map { intent ->
            run {
                val d = device(permissions = arrayOf(POST_NOTIFICATIONS))
                d.withoutPermissionRun(intent)
                d.requests.size
            }
        }

        assertEquals(listOf(0, 0), outcomes)
    }
}
