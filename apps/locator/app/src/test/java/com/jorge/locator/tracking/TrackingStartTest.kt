package com.jorge.locator.tracking

import android.Manifest.permission.ACCESS_COARSE_LOCATION
import android.Manifest.permission.ACCESS_FINE_LOCATION
import android.Manifest.permission.POST_NOTIFICATIONS
import com.jorge.locator.foreground.BOOT
import com.jorge.locator.foreground.BUSY
import com.jorge.locator.foreground.IDLE
import com.jorge.locator.foreground.OLD
import com.jorge.locator.foreground.SHELL
import com.jorge.locator.foreground.StartIntent
import com.jorge.locator.foreground.noPosition
import org.junit.Assert.assertEquals
import org.junit.Test

class TrackingStartTest : TrackingTestBase() {
    private val boot = "boot" to BOOT
    private val restart = "restart" to null
    private val shell = "shell" to SHELL

    @Test
    fun `TC-126 every start opens one high accuracy moving request and the passive listener`() {
        val outcomes = listOf(boot, restart, shell).map { (name, intent) ->
            run {
                val d = device(source = noPosition())
                d.start(intent)
                val active = d.tracking.activeRequests
                name to listOf(
                    active.size,
                    active.all { it.isMoving() },
                    d.tracking.passiveRegistered,
                    d.tracking.opened.all { it.kind == RequestKind.HIGH },
                )
            }
        }

        assertEquals(
            listOf("boot", "restart", "shell").map { it to listOf(1, true, true, true) },
            outcomes,
        )
    }

    @Test
    fun `TC-127 without Play services one network moving request stays open for an hour`() {
        val seen = run {
            val d = device(permissions = WITH_PERMISSIONS, playServices = false)
            d.start(BOOT)
            (0L..3_600_000L step 300_000L).map {
                d.at(it)
                d.tracking.activeRequests.map { r -> r.isMoving(RequestKind.NETWORK) }
            }
        }

        assertEquals(List(13) { listOf(true) }, seen)
    }

    @Test
    fun `TC-128 without location or notifications tracking never starts and the service stops`() {
        val missing = listOf(
            "no location" to arrayOf(POST_NOTIFICATIONS),
            "no notifications" to arrayOf(ACCESS_FINE_LOCATION, ACCESS_COARSE_LOCATION),
            "neither" to emptyArray(),
        )
        val outcomes = missing.flatMap { (name, granted) ->
            listOf(boot, restart, shell).map { (kind, intent) ->
                run {
                    val d = device(permissions = granted, source = noPosition())
                    d.start(intent)
                    d.at(40_000)
                    "$name/$kind" to listOf(
                        d.tracking.opened.size,
                        d.tracking.passiveRegistrations,
                        d.serverFixes().size,
                        d.surface.running,
                    )
                }
            }
        }

        assertEquals(
            missing.flatMap { (name, _) ->
                listOf("boot", "restart", "shell").map { "$name/$it" to listOf(0, 0, 0, false) }
            },
            outcomes,
        )
    }

    @Test
    fun `TC-129 no start parameter dismissal or one-shot pauses tracking`() {
        val outcome = run {
            val d = device()
            d.start(BOOT)
            val events = listOf<() -> Unit>(
                { d.start(StartIntent(action = "STOP")) },
                { d.start(StartIntent(action = "com.jorge.locator.STOP")) },
                { d.start(StartIntent(extraKeys = setOf("stop"))) },
                { d.dismiss() },
                { d.start(SHELL) },
            )
            val after = events.map {
                it()
                listOf(
                    d.tracking.activeRequests.map { r -> r.isMoving() },
                    d.tracking.opened.size,
                    d.tracking.passiveRegistered,
                )
            }
            d.at(40_000)
            d.active(P1)
            after to d.serverLats().contains(10.0005)
        }

        assertEquals(List(5) { listOf(listOf(true), 1, true) } to true, outcome)
    }

    @Test
    fun `TC-130 the notification says Rastreo activo both still and moving`() {
        val outcome = run {
            val d = device()
            d.start(BOOT)
            d.at(1_000)
            val first = d.surface.visibleTexts
            d.at(60_000)
            d.report(Activity.STILL)
            d.at(61_000)
            d.active(P0)
            d.at(62_000)
            val still = d.surface.visibleTexts
            d.at(120_000)
            d.report(Activity.WALKING)
            d.at(121_000)
            val moving = d.surface.visibleTexts
            listOf(first, still, moving, d.surface.shown.any { it.text == OLD }, d.surface.ids)
        }

        assertEquals(listOf(listOf(IDLE), listOf(IDLE), listOf(IDLE), false, setOf(1)), outcome)
    }

    @Test
    fun `TC-131 a one-shot during tracking shows busy then Rastreo activo again`() {
        val outcome = run {
            val d = device()
            d.start(BOOT)
            d.at(10_000)
            d.start(SHELL)
            d.at(14_999)
            val during = d.surface.visibleTexts
            d.at(15_000)
            val after = d.surface.visibleTexts
            d.at(40_000)
            val sequence = d.surface.shown.map { it.text }
                .fold(emptyList<String>()) { acc, t -> if (acc.lastOrNull() == t) acc else acc + t }
            listOf(sequence, during, after, d.surface.ids)
        }

        assertEquals(listOf(listOf(IDLE, BUSY, IDLE), listOf(BUSY), listOf(IDLE), setOf(1)), outcome)
    }

    @Test
    fun `TC-132 dismissal while still brings Rastreo activo back without an active request`() {
        val outcome = run {
            val d = device()
            d.start(BOOT)
            d.at(60_000)
            d.report(Activity.STILL)
            d.at(61_000)
            d.active(P0)
            val afterEach = (1..3).map {
                d.dismiss()
                listOf(d.surface.visibleTexts, d.tracking.activeRequests.size)
            }
            listOf(afterEach, d.surface.ids, d.tracking.opened.size)
        }

        assertEquals(listOf(List(3) { listOf(listOf(IDLE), 0) }, setOf(1), 2), outcome)
    }
}
