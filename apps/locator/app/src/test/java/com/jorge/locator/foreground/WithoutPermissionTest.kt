package com.jorge.locator.foreground

import android.Manifest.permission.ACCESS_COARSE_LOCATION
import android.Manifest.permission.ACCESS_FINE_LOCATION
import android.Manifest.permission.POST_NOTIFICATIONS
import com.jorge.locator.FakeLocationSource
import com.jorge.locator.FakePermissionState
import com.jorge.locator.location.HI
import com.jorge.locator.location.HI_FIX_JSON
import com.jorge.locator.location.NO_FIX_JSON
import com.jorge.locator.location.json
import kotlinx.coroutines.delay
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File

class WithoutPermissionTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private fun TestScope.service(
        vararg granted: String,
        source: FakeLocationSource = hiAfter5s(),
        dir: File = tmp.root,
    ) = ServiceHarness(this, dir, FakePermissionState(*granted), source)

    /** TC-081's run: notifications granted, location not, no position, shell command at T0. */
    private fun TestScope.withoutLocationOneShot(): Pair<ServiceHarness, List<String>> {
        val s = service(POST_NOTIFICATIONS, source = noPosition())
        s.start(SHELL)
        s.at(1_000)
        val during = s.surface.visibleTexts
        s.at(40_000)
        return s to during
    }

    @Test
    fun `TC-081 without location the one-shot is visible then the service stops with no_fix`() = runTest {
        val (s, during) = withoutLocationOneShot()

        assertEquals(
            listOf(listOf(BUSY), NO_FIX_JSON, emptyList<String>(), false),
            listOf(during, s.cache(), s.surface.visibleTexts, s.surface.running),
        )
    }

    @Test
    fun `TC-082 boot and restart without location show nothing and do not run`() = runTest {
        val outcomes = listOf(BOOT, null).mapIndexed { i, start ->
            val s = service(POST_NOTIFICATIONS, dir = File(tmp.root, "run$i"))
            s.start(start)
            s.at(40_000)
            listOf(s.surface.shown.size, s.source.requests, s.cache(), s.surface.running)
        }

        assertEquals(List(2) { listOf(0, 0, PREV_JSON, false) }, outcomes)
    }

    @Test
    fun `TC-083 a late dismissal does not revive a stopped service`() = runTest {
        val (s, _) = withoutLocationOneShot()
        val shownBefore = s.surface.shown.size

        s.start(DISMISSAL)

        assertEquals(
            listOf(shownBefore, emptyList<String>(), false),
            listOf(s.surface.shown.size, s.surface.visibleTexts, s.surface.running),
        )
    }

    @Test
    fun `TC-084 once location is granted a shell command runs the service again`() = runTest {
        val (s, _) = withoutLocationOneShot()
        s.permissions.granted += listOf(ACCESS_FINE_LOCATION, ACCESS_COARSE_LOCATION)
        s.source.highAccuracy = { delay(5_000); HI }

        s.start(SHELL)
        s.at(41_000)
        val during = s.surface.visibleTexts
        s.at(80_000)

        assertEquals(
            listOf(listOf(BUSY), listOf(IDLE), json(HI_FIX_JSON), true, ForegroundType.LOCATION),
            listOf(
                during,
                s.surface.visibleTexts,
                s.cache()?.let { json(it) },
                s.surface.running,
                s.surface.lastForegroundType,
            ),
        )
    }

    @Test
    fun `TC-085 without notifications a shell command writes no_fix without asking for location`() = runTest {
        val s = service(*LOCATION)

        s.start(SHELL)
        s.at(40_000)

        assertEquals(
            listOf(NO_FIX_JSON, 0, false),
            listOf(s.cache(), s.source.requests, s.surface.running),
        )
    }

    @Test
    fun `TC-086 boot and restart without notifications do not run`() = runTest {
        val outcomes = listOf(BOOT, null).mapIndexed { i, start ->
            val s = service(*LOCATION, dir = File(tmp.root, "run$i"))
            s.start(start)
            s.at(40_000)
            listOf(s.source.requests, s.cache(), s.surface.running)
        }

        assertEquals(List(2) { listOf(0, PREV_JSON, false) }, outcomes)
    }

    @Test
    fun `TC-087 without any permission a shell command writes no_fix and does not run`() = runTest {
        val s = service()

        s.start(SHELL)
        s.at(40_000)

        assertEquals(
            listOf(NO_FIX_JSON, 0, false),
            listOf(s.cache(), s.source.requests, s.surface.running),
        )
    }

    @Test
    fun `TC-088 without location and with an unwritable cache nothing throws and the service stops`() = runTest {
        val s = service(POST_NOTIFICATIONS, source = noPosition())

        val outcome = readOnly(tmp.root) {
            s.start(SHELL)
            s.at(40_000)
            listOf(s.cache(), s.surface.running, s.surface.visibleTexts)
        }

        assertEquals(listOf(PREV_JSON, false, emptyList<String>()), outcome)
    }
}
