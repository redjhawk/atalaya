package com.jorge.locator.tracking

import android.Manifest.permission.POST_NOTIFICATIONS
import com.jorge.locator.foreground.BOOT
import com.jorge.locator.foreground.SHELL
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.longOrNull
import org.junit.Assert.assertEquals
import org.junit.Test

class TrackingStatusContractTest : TrackingTestBase() {
    /** Why [tracking] breaks the contract of FR-TRKSTATUS-015, or null when it keeps it. */
    private fun problem(tracking: JsonElement?): String? {
        val obj = tracking as? JsonObject ?: return "not an object: $tracking"
        val state = (obj["state"] as? JsonPrimitive)?.takeIf { it.isString }?.content
        val since = obj["since"]
        return when {
            state !in setOf("moving", "still", "reduced", "no_permission") -> "state: $tracking"
            state == "still" -> {
                val value = (since as? JsonPrimitive)?.takeIf { !it.isString }?.longOrNull
                if (value == null || value <= 0 || since.toString().contains('.')) "since: $tracking" else null
            }
            since != null -> "since without still: $tracking"
            else -> null
        }
    }

    @Test
    fun `TC-274 every sample of every run carries a valid tracking state`() {
        val runs: List<Pair<Array<String>, TrackingHarness.() -> Unit>> = listOf(
            WITH_RECOGNITION to { startRun(BOOT) },
            WITH_RECOGNITION to { startRun(null) },
            WITH_RECOGNITION to { startRun(SHELL) },
            WITH_RECOGNITION to { startRun(BOOT, level = 10) },
            WITH_RECOGNITION to { stillThenFixRun() },
            WITH_RECOGNITION to { noMovementRun() },
            WITH_RECOGNITION to { backToMovingRun(passive = false) },
            WITH_RECOGNITION to { backToMovingRun(passive = true) },
            WITH_RECOGNITION to { reducedRun(still = true) },
            WITH_RECOGNITION to { reducedRun(still = false) },
            WITH_RECOGNITION to { reducedWhileStillRun() },
            WITH_RECOGNITION to { permissionRun() },
            arrayOf(POST_NOTIFICATIONS) to { withoutPermissionRun(SHELL) },
            WITH_RECOGNITION to { offlineRun() },
        )
        val outcome = runs.map { (permissions, scenario) ->
            run {
                val d = device(permissions = permissions)
                d.scenario()
                val trackings = d.serverTrackings()
                trackings.isNotEmpty() to trackings.mapNotNull { problem(it) }
            }
        }

        assertEquals(List(runs.size) { true to emptyList<String>() }, outcome)
    }
}
