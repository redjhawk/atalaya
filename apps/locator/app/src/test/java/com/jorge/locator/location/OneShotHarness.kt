@file:OptIn(ExperimentalCoroutinesApi::class)

package com.jorge.locator.location

import com.jorge.locator.FakeDeviceState
import com.jorge.locator.FakeLocationSource
import com.jorge.locator.VirtualClock
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import java.io.File

// Example values of testcases.md (all fake).
const val T0 = 1_000_000_000_000L
val HI = Reading(lat = 1.234567, lon = 2.345678, acc = 4.5, prov = "gps", timeMs = 1_000_000_004_000L)
val LAST_2M = Reading(lat = -1.5, lon = -2.5, acc = 20.0, prov = "fused", timeMs = 999_999_910_000L)
val LAST_OLD = LAST_2M.copy(timeMs = 999_999_909_999L)
val NET = Reading(lat = 3.5, lon = 4.5, acc = 150.0, prov = "network", timeMs = 1_000_000_010_000L)

val HI_FIX = Fix(lat = 1.234567, lon = 2.345678, acc = 4.5, ts = 1_000_000_004_000L, prov = "gps")
const val HI_FIX_JSON = """{"lat":1.234567,"lon":2.345678,"acc":4.5,"ts":1000000004000,"prov":"gps"}"""
const val NO_FIX_JSON = """{"error":"no_fix"}"""

/** What a test sees of one request: the report once delivered and the injected clock at that moment. */
class Observation {
    var report: Report? = null
    var atMs: Long? = null
}

/** Watches [deferred] and records its report and the clock at delivery. */
fun TestScope.observe(deferred: Deferred<Report>, clock: Clock): Observation {
    val observation = Observation()
    backgroundScope.launch {
        val report = deferred.await()
        observation.atMs = clock.nowMs()
        observation.report = report
    }
    return observation
}

/** A clock that reads T0 now and follows the test's virtual time from here. */
fun TestScope.clockAtT0(): Clock = VirtualClock(testScheduler, T0 - testScheduler.currentTime)

/** Requests one one-shot at T0 and lets virtual time run [untilMs] past it. */
fun TestScope.runOneShot(
    source: FakeLocationSource,
    dir: File,
    device: FakeDeviceState = FakeDeviceState(),
    clock: Clock = clockAtT0(),
    untilMs: Long = 40_000L,
): Observation {
    val oneShot = OneShot(source, device, LastFixCache(dir), clock, backgroundScope)
    val observation = observe(oneShot.request(), clock)
    advanceTimeBy(untilMs)
    runCurrent()
    return observation
}

fun json(text: String): JsonElement = Json.parseToJsonElement(text)

fun readCache(dir: File): JsonElement = json(File(dir, "last.json").readText())
