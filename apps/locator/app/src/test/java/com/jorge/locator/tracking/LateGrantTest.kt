package com.jorge.locator.tracking

import android.Manifest.permission.ACTIVITY_RECOGNITION
import com.jorge.locator.foreground.BOOT
import com.jorge.locator.foreground.BUSY
import com.jorge.locator.foreground.IDLE
import com.jorge.locator.foreground.SHELL
import com.jorge.locator.foreground.StartIntent
import com.jorge.locator.location.HI_FIX_JSON
import com.jorge.locator.queue.json
import kotlinx.coroutines.test.TestScope
import org.junit.Assert.assertEquals
import org.junit.Test

/** The agent's start intent: an other start, neither boot nor dismissal, without extras. */
private val OTHER = StartIntent(action = "com.example.locator.action.OTHER")

class LateGrantTest : TrackingTestBase() {
    /** Android sends no event on a runtime grant: only the permission state changes. */
    private fun TrackingHarness.grantRecognition() {
        permissions.granted += ACTIVITY_RECOGNITION
    }

    /** "Late-grant start": boot at T0 without recognition, `P0` stored at T0+30000, the grant at T0+60000. */
    private fun TestScope.lateGrantStart(): TrackingHarness {
        val d = device(permissions = WITH_PERMISSIONS)
        d.start(BOOT)
        d.at(30_000)
        d.active(P0)
        d.at(60_000)
        d.grantRecognition()
        return d
    }

    /** TC-174 up to T0+3960000; returns the device and what it observed. */
    private fun TestScope.stillAfterLateGrant(): Pair<TrackingHarness, List<Any>> {
        val d = lateGrantStart()
        d.at(360_000)
        val beforeStill = d.tracking.activeRequests.map { it.isMoving() }
        d.report(Activity.STILL)
        d.at(363_000)
        d.active(NEAR0)
        val still = (363_000L..3_960_000L step 60_000L).map {
            d.at(it)
            d.tracking.activeRequests.size to d.tracking.passiveRegistered
        } + listOf(d.tracking.activeRequests.size to d.tracking.passiveRegistered)
        return d to listOf(beforeStill, d.serverLats(), d.serverTs(), still.distinct(), d.surface.running)
    }

    private fun TrackingHarness.lats(lat: Double) = serverLats().count { it == lat }

    private fun List<String>.collapsed() = fold(emptyList<String>()) { acc, t -> if (acc.lastOrNull() == t) acc else acc + t }

    @Test
    fun `TC-174 a grant with tracking running is used within 5 min and the next STILL closes the active request`() {
        val outcome = run { stillAfterLateGrant().second }

        assertEquals(
            listOf(
                listOf(true),
                listOf(10.0, 10.0004),
                listOf(1_000_000_030_000L, 1_000_000_363_000L),
                listOf(0 to true),
                true,
            ),
            outcome,
        )
    }

    @Test
    fun `TC-175 an order right after the grant uses recognition at once and is served as usual`() {
        val orders = listOf<Pair<String, TrackingHarness.() -> Unit>>(
            "shell command" to { start(SHELL) },
            "fix command" to { requestFix() },
            "other start" to { start(OTHER) },
        )
        val outcomes = orders.map { (name, order) ->
            run {
                val d = lateGrantStart()
                d.order()
                d.at(70_000)
                d.report(Activity.STILL)
                d.at(73_000)
                d.active(NEAR0)
                d.at(80_000)
                val common = listOf(
                    d.lats(10.0004),
                    d.serverTs().count { it == 1_000_000_073_000L },
                    d.tracking.activeRequests.size,
                    d.lats(10.0),
                )
                val oneShot = if (name == "other start") {
                    emptyList()
                } else {
                    listOf(d.cache()?.let { json(it) }, d.surface.shown.map { it.text }.collapsed(), d.surface.ids.size)
                }
                name to common + oneShot
            }
        }

        val common = listOf(1, 1, 0, 1)
        val oneShot = listOf(json(HI_FIX_JSON), listOf(IDLE, BUSY, IDLE), 1)
        assertEquals(
            listOf(
                "shell command" to common + oneShot,
                "fix command" to common + oneShot,
                "other start" to common,
            ),
            outcomes,
        )
    }

    @Test
    fun `TC-176 the grant does not restart tracking, lose or duplicate a point or show a new notification`() {
        val outcome = run {
            val d = lateGrantStart()
            val texts = mutableListOf(d.surface.visibleTexts)
            val active = (60_000L..360_000L step 30_000L).map {
                d.at(it)
                d.tracking.activeRequests.size
            }.toMutableList()
            texts += d.surface.visibleTexts
            d.at(400_000)
            d.active(P1)
            active += d.tracking.activeRequests.size
            d.at(420_000)
            active += d.tracking.activeRequests.size
            val openedBeforeStill = d.tracking.opened.size
            d.report(Activity.STILL)
            d.at(423_000)
            d.active(P2)
            texts += d.surface.visibleTexts
            listOf(
                openedBeforeStill,
                active.max(),
                d.serverLats(),
                d.surface.ids.size,
                d.surface.shown.size,
                texts,
            )
        }

        assertEquals(
            listOf(1, 1, listOf(10.0, 10.0005, 10.001), 1, 1, List(3) { listOf(IDLE) }),
            outcome,
        )
    }

    @Test
    fun `TC-177 repeated orders and clock marks after the grant open no second request and give one stop point`() {
        val outcome = run {
            val d = lateGrantStart()
            val orders = listOf<Pair<Long, TrackingHarness.() -> Unit>>(
                70_000L to { start(SHELL) },
                80_000L to { start(SHELL) },
                90_000L to { start(SHELL) },
                100_000L to { requestFix() },
                110_000L to { requestFix() },
                120_000L to { start(OTHER) },
                121_000L to { start(OTHER) },
            )
            val active = mutableListOf<Int>()
            orders.forEach { (at, order) ->
                d.at(at)
                d.order()
                active += d.tracking.activeRequests.size
            }
            (130_000L..1_800_000L step 30_000L).forEach {
                d.at(it)
                active += d.tracking.activeRequests.size
            }
            d.report(Activity.STILL)
            d.at(1_803_000)
            d.active(NEAR0)
            val afterStop = d.tracking.activeRequests.size
            val opened = d.tracking.opened.size
            val fixes = d.serverFixes().size
            d.at(1_900_000)
            d.report(Activity.STILL)
            d.at(1_910_000)
            listOf(
                active.distinct(),
                afterStop,
                d.lats(10.0004),
                d.tracking.opened.size - opened,
                d.serverFixes().size - fixes,
            )
        }

        assertEquals(listOf(listOf(1), 0, 1, 0, 0), outcome)
    }

    @Test
    fun `TC-178 movement resumes after a late-grant stop`() {
        val outcome = run {
            val (d, _) = stillAfterLateGrant()
            val still = d.tracking.activeRequests.size
            d.report(Activity.WALKING)
            val moving = d.tracking.activeRequests.map { it.isMoving() }
            d.at(4_020_000)
            d.active(P2)
            listOf(still, moving, d.serverLats().contains(10.001))
        }

        assertEquals(listOf(0, listOf(true), true), outcome)
    }

    @Test
    fun `TC-179 after a late grant the stop request closes 30 s after STILL without a reading`() {
        val outcome = run {
            val d = lateGrantStart()
            d.at(360_000)
            d.report(Activity.STILL)
            d.at(389_999)
            val before = d.tracking.activeRequests.size
            d.at(390_000)
            val atLimit = d.tracking.activeRequests.size
            d.at(400_000)
            listOf(before, atLimit, d.serverLats())
        }

        assertEquals(listOf(1, 0, listOf(10.0)), outcome)
    }

    @Test
    fun `TC-180 a grant without Google Play services changes nothing`() {
        val outcome = run {
            val d = device(permissions = WITH_PERMISSIONS, playServices = false)
            d.start(BOOT)
            d.at(60_000)
            d.grantRecognition()
            val seen = mutableListOf<List<Boolean>>()
            (listOf(70_000L, 1_000_000L) + (60_000L..3_600_000L step 30_000L)).sorted().forEach {
                d.at(it)
                if (it == 70_000L) d.start(SHELL)
                if (it == 1_000_000L) d.report(Activity.STILL)
                seen += d.tracking.activeRequests.map { r -> r.isMoving(RequestKind.NETWORK) }
            }
            seen.distinct() to d.tracking.opened.size
        }

        assertEquals(listOf(listOf(true)) to 1, outcome)
    }

    @Test
    fun `TC-181 without the grant the clock marks change nothing`() {
        val outcome = run {
            val d = device(permissions = WITH_PERMISSIONS)
            d.start(BOOT)
            val seen = mutableListOf<List<Boolean>>()
            (listOf(1_000_000L) + (0L..3_600_000L step 30_000L)).sorted().forEach {
                d.at(it)
                if (it == 1_000_000L) d.report(Activity.STILL)
                seen += d.tracking.activeRequests.map { r -> r.isMoving() }
            }
            seen.distinct() to d.tracking.opened.size
        }

        assertEquals(listOf(listOf(true)) to 1, outcome)
    }
}
