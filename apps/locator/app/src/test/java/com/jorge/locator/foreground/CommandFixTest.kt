package com.jorge.locator.foreground

import android.Manifest.permission.ACCESS_FINE_LOCATION
import com.jorge.locator.FakePermissionState
import com.jorge.locator.location.HI
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/** A fix asked by a command (#31) behaves as a start of the service and can be waited for. */
class CommandFixTest {
    @get:Rule
    val tmp = TemporaryFolder()

    @Test
    fun `a command fix runs the one-shot in the foreground and returns its report`() = runTest {
        val s = ServiceHarness(this, tmp.root, FakePermissionState(*WITH_PERMISSIONS), hiAfter5s())
        s.start(BOOT)

        val request = s.requestFix()!!
        assertEquals(listOf(BUSY), s.surface.visibleTexts)
        s.at(6_000)

        assertEquals(HI.lat, request.getCompleted().fix!!.lat, 0.0)
        assertEquals(listOf(IDLE), s.surface.visibleTexts)
    }

    @Test
    fun `a command fix while another is running joins it`() = runTest {
        val s = ServiceHarness(this, tmp.root, FakePermissionState(*WITH_PERMISSIONS), hiAfter5s())
        val first = s.requestFix()

        assertSame(first, s.requestFix())
    }

    @Test
    fun `without the notification permission there is nothing to wait for`() = runTest {
        val s = ServiceHarness(this, tmp.root, FakePermissionState(ACCESS_FINE_LOCATION), hiAfter5s())

        assertNull(s.requestFix())
    }
}
