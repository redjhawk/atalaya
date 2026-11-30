package com.jorge.locator.location

import com.jorge.locator.FakeClock
import com.jorge.locator.FakeLocationSource
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Test

class LocatorTest {
    @Test
    fun `TC-013 fix copies reading and takes time from injected clock`() = runTest {
        val source = FakeLocationSource(Reading(lat = 1.234567, lon = 2.345678, acc = 12.5, prov = "gps"))
        val locator = Locator(source, FakeClock(1000000000000L))

        assertEquals(
            Fix(lat = 1.234567, lon = 2.345678, acc = 12.5, ts = 1000000000000L, prov = "gps"),
            locator.fix(),
        )
    }

    @Test
    fun `TC-014 fix ignores the reading own time`() = runTest {
        val source = FakeLocationSource(
            Reading(lat = 1.234567, lon = 2.345678, acc = 12.5, prov = "gps", timeMs = 1500000000000L),
        )
        val locator = Locator(source, FakeClock(1000000000000L))

        assertEquals(1000000000000L, locator.fix().ts)
    }

    @Test
    fun `TC-015 negative coordinates zero accuracy and network provider pass unchanged`() = runTest {
        val source = FakeLocationSource(Reading(lat = -1.5, lon = -2.5, acc = 0.0, prov = "network"))
        val locator = Locator(source, FakeClock(1000000000000L))

        assertEquals(
            Fix(lat = -1.5, lon = -2.5, acc = 0.0, ts = 1000000000000L, prov = "network"),
            locator.fix(),
        )
    }

    @Test
    fun `TC-016 repeated fixes follow the clock without waiting`() = runTest {
        val source = FakeLocationSource(Reading(lat = 1.234567, lon = 2.345678, acc = 12.5, prov = "gps"))
        val clock = FakeClock(1000000000000L)
        val locator = Locator(source, clock)

        val first = locator.fix().ts
        clock.nowMs = 1000000005000L
        val second = locator.fix().ts

        assertEquals(listOf(1000000000000L, 1000000005000L), listOf(first, second))
    }
}
