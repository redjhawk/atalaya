package com.jorge.locator.foreground

import com.jorge.locator.FakeLocationSource
import com.jorge.locator.FakePermissionState
import com.jorge.locator.SurfaceEvent
import com.jorge.locator.location.HI
import com.jorge.locator.location.HI_FIX_JSON
import com.jorge.locator.location.NO_FIX_JSON
import com.jorge.locator.location.json
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.delay
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File

class LocationServiceCoreTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private fun TestScope.service(
        source: FakeLocationSource = hiAfter5s(),
        dir: File = tmp.root,
        prev: String? = PREV_JSON,
    ) = ServiceHarness(this, dir, FakePermissionState(*WITH_PERMISSIONS), source, prev)

    private fun jsonOrNull(text: String?) = text?.let { json(it) }

    /** Consecutive notification texts shown or updated, without repeats. */
    private fun ServiceHarness.textSequence(): List<String> =
        surface.shown.map { it.text }.fold(emptyList()) { acc, t -> if (acc.lastOrNull() == t) acc else acc + t }

    @Test
    fun `TC-061 shell command runs the service in the foreground busy then idle with the fix cached`() = runTest {
        val s = service()

        s.start(SHELL)
        s.at(1_000)
        val during = listOf(s.surface.running, s.surface.lastForegroundType, s.surface.visibleTexts)
        s.at(40_000)
        val after = listOf(
            jsonOrNull(s.cache()),
            s.surface.visible.keys.toList(),
            s.surface.ids,
            s.surface.visibleTexts,
            s.surface.running,
            s.surface.events.contains(SurfaceEvent.Stop),
        )

        assertEquals(
            listOf(
                listOf(true, ForegroundType.LOCATION, listOf(BUSY)),
                listOf(json(HI_FIX_JSON), listOf(1), setOf(1), listOf(IDLE), true, false),
            ),
            listOf(during, after),
        )
    }

    @Test
    fun `TC-062 one-shot without fix writes no_fix at the limit and leaves the service idle`() = runTest {
        val s = service(source = noPosition())

        s.start(SHELL)
        s.at(29_999)
        val before = s.surface.visibleTexts
        s.at(30_000)

        assertEquals(
            listOf(listOf(BUSY), NO_FIX_JSON, listOf(IDLE), true),
            listOf(before, s.cache(), s.surface.visibleTexts, s.surface.running),
        )
    }

    @Test
    fun `TC-063 unwritable cache keeps the previous content and the service returns to idle`() = runTest {
        val s = service()

        val outcome = readOnly(tmp.root) {
            s.start(SHELL)
            s.at(40_000)
            listOf(s.cache(), s.surface.visibleTexts, s.surface.running)
        }

        assertEquals(listOf(PREV_JSON, listOf(IDLE), true), outcome)
    }

    @Test
    fun `TC-064 idle asks no further one-shot and keeps tracking open over ten minutes`() = runTest {
        val s = service()
        s.start(SHELL)
        s.at(40_000)

        s.at(640_000)

        assertEquals(
            listOf(1, 3, 1, json(HI_FIX_JSON), listOf(IDLE), true),
            listOf(
                s.source.highAccuracyRequests,
                s.source.requests,
                s.tracking.activeRequests.size,
                jsonOrNull(s.cache()),
                s.surface.visibleTexts,
                s.surface.running,
            ),
        )
    }

    @Test
    fun `TC-065 shell command while running idle reuses the one notification idle busy idle`() = runTest {
        val s = service()
        s.start(BOOT)

        s.start(SHELL)
        s.at(40_000)

        assertEquals(
            listOf(listOf(IDLE, BUSY, IDLE), setOf(1), listOf(IDLE), json(HI_FIX_JSON)),
            listOf(s.textSequence(), s.surface.ids, s.surface.visibleTexts, jsonOrNull(s.cache())),
        )
    }

    @Test
    fun `TC-066 repeated shell command during a one-shot joins it`() = runTest {
        val s = service()

        s.start(SHELL)
        s.at(2_000)
        s.start(SHELL)
        s.at(40_000)

        assertEquals(
            listOf(1, setOf(1), listOf(IDLE), true),
            listOf(s.source.highAccuracyRequests, s.surface.ids, s.surface.visibleTexts, s.surface.running),
        )
    }

    @Test
    fun `TC-067 shell command after a one-shot ended runs a new one`() = runTest {
        val s = service()
        s.start(SHELL)
        s.at(40_000)
        s.source.highAccuracy = { delay(5_000); HI.copy(lat = 7.5) }

        s.start(SHELL)
        s.at(41_000)
        val during = s.surface.visibleTexts
        s.at(80_000)

        assertEquals(
            listOf(
                listOf(BUSY),
                listOf(IDLE),
                json("""{"lat":7.5,"lon":2.345678,"acc":4.5,"ts":1000000004000,"prov":"gps"}"""),
                setOf(1),
            ),
            listOf(during, s.surface.visibleTexts, jsonOrNull(s.cache()), s.surface.ids),
        )
    }

    @Test
    fun `TC-068 every notification is silent minimal and shows no position or time`() = runTest {
        val s = service()

        s.start(SHELL)
        s.at(40_000)
        val violations = s.surface.shown.filter {
            it.channel.importance != Importance.LOW ||
                it.actions.isNotEmpty() ||
                it.expandedText != null ||
                it.showsTime ||
                "1.234567" in it.text ||
                "1000000004000" in it.text
        }

        assertEquals(
            listOf(setOf(BUSY, IDLE), emptyList<ServiceNotification>()),
            listOf(s.surface.shown.map { it.text }.toSet(), violations),
        )
    }

    @Test
    fun `TC-069 dismissal in idle shows the notification again`() = runTest {
        val s = service()
        s.start(BOOT)

        s.dismiss()

        assertEquals(
            listOf(listOf(1), listOf(IDLE), true),
            listOf(s.surface.visible.keys.toList(), s.surface.visibleTexts, s.surface.running),
        )
    }

    @Test
    fun `TC-070 dismissal during a one-shot keeps the busy text`() = runTest {
        val s = service()
        s.start(SHELL)
        s.at(2_000)

        s.dismiss()
        s.at(2_001)
        val during = s.surface.visibleTexts
        s.at(40_000)

        assertEquals(
            listOf(listOf(BUSY), listOf(IDLE), setOf(1)),
            listOf(during, s.surface.visibleTexts, s.surface.ids),
        )
    }

    @Test
    fun `TC-071 repeated dismissals always bring the idle notification back`() = runTest {
        val s = service()
        s.start(BOOT)

        val afterEach = (1..3).map {
            s.dismiss()
            s.surface.visibleTexts
        }

        assertEquals(
            listOf(listOf(listOf(IDLE), listOf(IDLE), listOf(IDLE)), setOf(1), true),
            listOf(afterEach, s.surface.ids, s.surface.running),
        )
    }

    @Test
    fun `TC-072 a whole run uses a single notification and never shows two`() = runTest {
        val s = service()

        s.start(BOOT)
        s.start(SHELL)
        s.at(40_000)
        s.dismiss()
        s.source.highAccuracy = { awaitCancellation() }
        s.source.lastKnown = { null }
        s.source.network = { awaitCancellation() }
        s.start(SHELL)
        s.at(80_000)
        s.restartInNewProcess(noPosition())
        s.at(120_000)

        assertEquals(
            listOf(setOf(1), 0, listOf(IDLE)),
            listOf(s.surface.ids, s.surface.inconsistentStates, s.surface.visibleTexts),
        )
    }

    @Test
    fun `TC-073 no action or extra stops the service in idle or during a one-shot`() = runTest {
        val others = listOf(
            StartIntent(action = "STOP"),
            StartIntent(action = "com.jorge.locator.STOP"),
            StartIntent(action = "android.intent.action.DELETE"),
            StartIntent(extraKeys = setOf("stop")),
        )
        val outcomes = others.flatMapIndexed { i, other ->
            val idle = service(dir = File(tmp.root, "idle$i"))
            idle.start(BOOT)
            idle.start(other)
            idle.at(40_000)

            val busy = service(dir = File(tmp.root, "busy$i"))
            busy.start(SHELL)
            busy.at(2_000)
            busy.start(other)
            busy.at(40_000)

            listOf(
                listOf(idle.surface.running, idle.surface.visible.size),
                listOf(busy.surface.running, busy.surface.visible.size, jsonOrNull(busy.cache()), busy.surface.visibleTexts),
            )
        }

        val expected = others.flatMap {
            listOf(listOf(true, 1), listOf(true, 1, json(HI_FIX_JSON), listOf(IDLE)))
        }
        assertEquals(expected, outcomes)
    }

    @Test
    fun `TC-074 boot start runs idle in the foreground without any one-shot`() = runTest {
        val s = service()

        s.start(BOOT)
        s.at(40_000)

        assertEquals(
            listOf(true, ForegroundType.LOCATION, listOf(IDLE), false, 0, PREV_JSON),
            listOf(
                s.surface.running,
                s.surface.lastForegroundType,
                s.surface.visibleTexts,
                s.surface.shown.any { it.text == BUSY },
                s.source.requests,
                s.cache(),
            ),
        )
    }

    @Test
    fun `TC-075 boot start without a cache does not create one`() = runTest {
        val s = service(prev = null)

        s.start(BOOT)

        assertEquals(listOf(null, listOf(IDLE)), listOf(s.cache(), s.surface.visibleTexts))
    }

    @Test
    fun `TC-076 boot start during a one-shot neither starts another nor cuts it`() = runTest {
        val s = service()
        s.start(SHELL)
        s.at(2_000)

        s.start(BOOT)
        s.at(4_999)
        val during = s.surface.visibleTexts
        s.at(40_000)

        assertEquals(
            listOf(listOf(BUSY), listOf(IDLE), 1, setOf(1), json(HI_FIX_JSON)),
            listOf(during, s.surface.visibleTexts, s.source.highAccuracyRequests, s.surface.ids, jsonOrNull(s.cache())),
        )
    }

    @Test
    fun `TC-077 restart after a kill runs idle and asks to be restarted again`() = runTest {
        val s = service()

        val result = s.start(null)
        s.at(40_000)

        assertEquals(
            listOf(true, listOf(IDLE), false, 0, PREV_JSON, AfterKill.RESTART),
            listOf(
                s.surface.running,
                s.surface.visibleTexts,
                s.surface.shown.any { it.text == BUSY },
                s.source.requests,
                s.cache(),
                result,
            ),
        )
    }

    @Test
    fun `TC-078 a one-shot in flight when the process dies is not resumed`() = runTest {
        val s = service(source = noPosition())
        s.start(SHELL)
        s.at(2_000)

        s.restartInNewProcess(hiAfter5s())
        s.at(40_000)

        assertEquals(
            listOf(PREV_JSON, 0, listOf(IDLE)),
            listOf(s.cache(), s.source.requests, s.surface.visibleTexts),
        )
    }

    @Test
    fun `TC-079 repeated restart keeps one idle notification`() = runTest {
        val s = service()

        s.start(null)
        s.start(null)

        assertEquals(
            listOf(setOf(1), listOf(IDLE), 0),
            listOf(s.surface.ids, s.surface.visibleTexts, s.source.requests),
        )
    }

    @Test
    fun `TC-080 every start kind asks Android to restart the service after a kill`() = runTest {
        val s = service()

        s.start(SHELL)
        s.start(BOOT)
        s.start(StartIntent(action = "STOP"))

        assertEquals(List(3) { AfterKill.RESTART }, s.results)
    }
}
