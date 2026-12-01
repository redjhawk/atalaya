package com.jorge.locator.location

import com.jorge.locator.FakeClock
import com.jorge.locator.FakeDeviceState
import com.jorge.locator.FakeLocationSource
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.delay
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.IOException

@OptIn(ExperimentalCoroutinesApi::class)
class OneShotTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private fun immediate(reading: Reading) = FakeLocationSource(highAccuracy = { reading })

    // --- FR-LOCSTATUS-012: the fix takes ts from the reading (TC-013 to TC-016 redefined) ---

    @Test
    fun `TC-013 fix copies the reading and takes ts from the reading time not the clock`() = runTest {
        val source = immediate(Reading(1.234567, 2.345678, 12.5, "gps", timeMs = 999_999_990_000L))

        val seen = runOneShot(source, tmp.root, clock = FakeClock(1_000_000_000_000L))

        assertEquals(Fix(1.234567, 2.345678, 12.5, 999_999_990_000L, "gps"), seen.report?.fix)
    }

    @Test
    fun `TC-014 reading time later than the clock is not clamped`() = runTest {
        val source = immediate(Reading(1.234567, 2.345678, 12.5, "gps", timeMs = 1_500_000_000_000L))

        val seen = runOneShot(source, tmp.root, clock = FakeClock(1_000_000_000_000L))

        assertEquals(1_500_000_000_000L, seen.report?.fix?.ts)
    }

    @Test
    fun `TC-015 negative coordinates zero accuracy and network provider pass unchanged`() = runTest {
        val source = immediate(Reading(-1.5, -2.5, 0.0, "network", timeMs = 999_999_999_000L))

        val seen = runOneShot(source, tmp.root, clock = FakeClock(1_000_000_000_000L))

        assertEquals(Fix(-1.5, -2.5, 0.0, 999_999_999_000L, "network"), seen.report?.fix)
    }

    @Test
    fun `TC-016 repeated fixes keep the reading time while the clock moves`() = runTest {
        val source = immediate(Reading(1.234567, 2.345678, 12.5, "gps", timeMs = 999_999_990_000L))
        val clock = FakeClock(1_000_000_000_000L)

        val first = runOneShot(source, tmp.root, clock = clock)
        clock.nowMs = 1_000_000_005_000L
        val second = runOneShot(source, tmp.root, clock = clock)

        assertEquals(listOf(999_999_990_000L, 999_999_990_000L), listOf(first.report?.fix?.ts, second.report?.fix?.ts))
    }

    // --- One-shot report ---

    @Test
    fun `TC-025 high-accuracy reading in time gives one report at its arrival with fix and sample`() = runTest {
        val source = FakeLocationSource(highAccuracy = { delay(5_000); HI })

        val seen = runOneShot(source, tmp.root)

        assertEquals(
            Pair(
                1_000_000_005_000L,
                Report(
                    fix = Fix(1.234567, 2.345678, 4.5, 1_000_000_004_000L, "gps"),
                    sample = Sample(1_000_000_005_000L, Battery(72, false), Network("mobile", -90)),
                ),
            ),
            Pair(seen.atMs, seen.report),
        )
    }

    @Test
    fun `TC-026 fallback is not used when the high-accuracy reading arrives in time`() = runTest {
        val source = FakeLocationSource(
            highAccuracy = { delay(5_000); HI },
            lastKnown = { LAST_2M },
            network = { delay(10_000); NET },
        )

        val seen = runOneShot(source, tmp.root)

        assertEquals(Fix(1.234567, 2.345678, 4.5, 1_000_000_004_000L, "gps"), seen.report?.fix)
    }

    @Test
    fun `TC-027 reading one millisecond before the time limit is used`() = runTest {
        val source = FakeLocationSource(
            highAccuracy = { delay(29_999); HI.copy(timeMs = 1_000_000_029_000L) },
            lastKnown = { LAST_2M },
        )

        val seen = runOneShot(source, tmp.root)

        assertEquals(
            Pair(1_000_000_029_999L, Fix(1.234567, 2.345678, 4.5, 1_000_000_029_000L, "gps")),
            Pair(seen.atMs, seen.report?.fix),
        )
    }

    @Test
    fun `TC-028 silent high-accuracy falls back at the limit to a last known exactly two minutes old`() = runTest {
        val startNs = System.nanoTime()
        val source = FakeLocationSource(highAccuracy = { awaitCancellation() }, lastKnown = { LAST_2M })

        val seen = runOneShot(source, tmp.root)
        val realElapsedMs = (System.nanoTime() - startNs) / 1_000_000

        assertEquals(
            Triple(
                1_000_000_030_000L,
                Report(
                    fix = Fix(-1.5, -2.5, 20.0, 999_999_910_000L, "fused"),
                    sample = Sample(1_000_000_030_000L, Battery(72, false), Network("mobile", -90)),
                ),
                true,
            ),
            Triple(seen.atMs, seen.report, realElapsedMs < 5_000),
        )
    }

    @Test
    fun `TC-029 last known older than two minutes is rejected and the network location is used`() = runTest {
        val source = FakeLocationSource(
            highAccuracy = { awaitCancellation() },
            lastKnown = { LAST_OLD },
            network = { delay(10_000); NET },
        )

        val seen = runOneShot(source, tmp.root)

        assertEquals(
            Triple(1_000_000_030_000L, Fix(3.5, 4.5, 150.0, 1_000_000_010_000L, "network"), 1_000_000_030_000L),
            Triple(seen.atMs, seen.report?.fix, seen.report?.sample?.ts),
        )
    }

    @Test
    fun `TC-030 without last known the network location is used at the limit`() = runTest {
        val source = FakeLocationSource(highAccuracy = { awaitCancellation() }, network = { delay(10_000); NET })

        val seen = runOneShot(source, tmp.root)

        assertEquals(
            Pair(1_000_000_030_000L, Fix(3.5, 4.5, 150.0, 1_000_000_010_000L, "network")),
            Pair(seen.atMs, seen.report?.fix),
        )
    }

    @Test
    fun `TC-031 a recent last known wins over the network location`() = runTest {
        val source = FakeLocationSource(
            highAccuracy = { awaitCancellation() },
            lastKnown = { LAST_2M },
            network = { delay(10_000); NET },
        )

        val seen = runOneShot(source, tmp.root)

        assertEquals(Fix(-1.5, -2.5, 20.0, 999_999_910_000L, "fused"), seen.report?.fix)
    }

    @Test
    fun `TC-032 the last known keeps its own provider`() = runTest {
        val fixes = listOf("gps", "fused", "network").map { prov ->
            val source = FakeLocationSource(
                highAccuracy = { awaitCancellation() },
                lastKnown = { LAST_2M.copy(prov = prov) },
            )
            runOneShot(source, tmp.newFolder()).report?.fix
        }

        assertEquals(
            listOf(
                Fix(-1.5, -2.5, 20.0, 999_999_910_000L, "gps"),
                Fix(-1.5, -2.5, 20.0, 999_999_910_000L, "fused"),
                Fix(-1.5, -2.5, 20.0, 999_999_910_000L, "network"),
            ),
            fixes,
        )
    }

    @Test
    fun `TC-033 a network fix is always labelled network`() = runTest {
        val source = FakeLocationSource(
            highAccuracy = { awaitCancellation() },
            network = { delay(10_000); NET.copy(prov = "fused") },
        )

        val seen = runOneShot(source, tmp.root)

        assertEquals("network", seen.report?.fix?.prov)
    }

    @Test
    fun `TC-034 no position from high-accuracy applies the fallback at once with age measured then`() = runTest {
        val source = FakeLocationSource(
            highAccuracy = { delay(3_000); null },
            lastKnown = { LAST_2M.copy(timeMs = 999_999_883_000L) },
            network = { delay(10_000); NET },
        )

        val seen = runOneShot(source, tmp.root)

        assertEquals(
            Triple(1_000_000_003_000L, Fix(-1.5, -2.5, 20.0, 999_999_883_000L, "fused"), 1_000_000_003_000L),
            Triple(seen.atMs, seen.report?.fix, seen.report?.sample?.ts),
        )
    }

    @Test
    fun `TC-035 high-accuracy error falls back and reports as soon as the network location arrives`() = runTest {
        val source = FakeLocationSource(
            highAccuracy = { delay(3_000); throw IOException("fake error") },
            network = { delay(12_000); NET.copy(timeMs = 1_000_000_012_000L) },
        )

        val seen = runOneShot(source, tmp.root)

        assertEquals(
            Triple(1_000_000_012_000L, Fix(3.5, 4.5, 150.0, 1_000_000_012_000L, "network"), 1_000_000_012_000L),
            Triple(seen.atMs, seen.report?.fix, seen.report?.sample?.ts),
        )
    }

    @Test
    fun `TC-036 old last known and silent network give a report without fix at the limit`() = runTest {
        // Per the technical specification, the last known is more than 2 minutes old already at T0+3000.
        val source = FakeLocationSource(
            highAccuracy = { delay(3_000); null },
            lastKnown = { LAST_2M.copy(timeMs = 999_999_882_999L) },
        )

        val seen = runOneShot(source, tmp.root)

        assertEquals(
            Triple(1_000_000_030_000L, null, 1_000_000_030_000L),
            Triple(seen.atMs, seen.report?.fix, seen.report?.sample?.ts),
        )
    }

    @Test
    fun `TC-037 no position from any source gives a report without fix exactly at the limit`() = runTest {
        val startNs = System.nanoTime()
        val source = FakeLocationSource(highAccuracy = { awaitCancellation() })
        val device = FakeDeviceState(Battery(level = 0, charging = true), Network(type = "none"))

        val seen = runOneShot(source, tmp.root, device = device)
        val realElapsedMs = (System.nanoTime() - startNs) / 1_000_000

        assertEquals(
            Triple(
                1_000_000_030_000L,
                Report(fix = null, sample = Sample(1_000_000_030_000L, Battery(0, true), Network("none", null))),
                true,
            ),
            Triple(seen.atMs, seen.report, realElapsedMs < 5_000),
        )
    }

    @Test
    fun `TC-038 sample carries battery and network at their bounds`() = runTest {
        val states = listOf(
            Battery(100, true) to Network("wifi", -60),
            Battery(50, false) to Network("wifi", null),
            Battery(50, false) to Network("mobile", -150),
            Battery(50, false) to Network("mobile", 0),
            Battery(50, false) to Network("none", -80),
        )

        val samples = states.map { (battery, network) ->
            val source = FakeLocationSource(highAccuracy = { delay(5_000); HI })
            val seen = runOneShot(source, tmp.newFolder(), device = FakeDeviceState(battery, network))
            seen.report?.sample?.let { it.battery to it.network }
        }

        assertEquals(
            listOf(
                Battery(100, true) to Network("wifi", -60),
                Battery(50, false) to Network("wifi", null),
                Battery(50, false) to Network("mobile", -150),
                Battery(50, false) to Network("mobile", 0),
                Battery(50, false) to Network("none", null),
            ),
            samples,
        )
    }

    @Test
    fun `TC-039 the sample is present when the fallback is used`() = runTest {
        val source = FakeLocationSource(highAccuracy = { awaitCancellation() }, lastKnown = { LAST_2M })
        val device = FakeDeviceState(Battery(33, false), Network("wifi", -70))

        val seen = runOneShot(source, tmp.root, device = device)

        assertEquals(Sample(1_000_000_030_000L, Battery(33, false), Network("wifi", -70)), seen.report?.sample)
    }

    @Test
    fun `TC-040 the report and the cache hold no WiFi name with or without fix`() = runTest {
        val sources = listOf(
            FakeLocationSource(highAccuracy = { delay(5_000); HI }),
            FakeLocationSource(highAccuracy = { null }, network = { null }),
        )

        val outcomes = sources.map { source ->
            val dir = tmp.newFolder()
            val seen = runOneShot(source, dir, device = FakeDeviceState(networkState = Network("wifi", -60)))
            val text = seen.report.toString() + java.io.File(dir, "last.json").readText()
            seen.report?.sample?.network to text.contains("EXAMPLE-SSID")
        }

        assertEquals(listOf(Network("wifi", -60) to false, Network("wifi", -60) to false), outcomes)
    }

    @Test
    fun `TC-041 repeated answers from the source give a single report`() = runTest {
        var answers = 0
        val source = FakeLocationSource(
            highAccuracy = {
                answers++
                if (answers == 1) {
                    delay(5_000)
                    HI
                } else {
                    delay(1_000)
                    HI.copy(lat = 9.0)
                }
            },
        )

        val seen = runOneShot(source, tmp.root, untilMs = 40_000L)

        assertEquals(
            Triple(1.234567, 1, json(HI_FIX_JSON)),
            Triple(seen.report?.fix?.lat, source.highAccuracyRequests, readCache(tmp.root)),
        )
    }

    @Test
    fun `TC-042 a reading after the time limit is ignored`() = runTest {
        val source = FakeLocationSource(highAccuracy = { delay(31_000); HI }, lastKnown = { LAST_2M })

        val seen = runOneShot(source, tmp.root, untilMs = 40_000L)

        assertEquals(
            Triple(
                1_000_000_030_000L,
                "fused",
                json("""{"lat":-1.5,"lon":-2.5,"acc":20.0,"ts":999999910000,"prov":"fused"}"""),
            ),
            Triple(seen.atMs, seen.report?.fix?.prov, readCache(tmp.root)),
        )
    }

    @Test
    fun `TC-043 a request while a one-shot is in flight joins it`() = runTest {
        val source = FakeLocationSource(highAccuracy = { delay(5_000); HI })
        val clock = clockAtT0()
        val oneShot = OneShot(source, FakeDeviceState(), LastFixCache(tmp.root), clock, backgroundScope)

        val first = observe(oneShot.request(), clock)
        advanceTimeBy(2_000)
        runCurrent()
        val second = observe(oneShot.request(), clock)
        advanceTimeBy(38_000)
        runCurrent()

        assertEquals(
            listOf(1_000_000_005_000L, 1_000_000_005_000L, HI_FIX, HI_FIX, 1, json(HI_FIX_JSON)),
            listOf(
                first.atMs,
                second.atMs,
                first.report?.fix,
                second.report?.fix,
                source.highAccuracyRequests,
                readCache(tmp.root),
            ),
        )
    }

    @Test
    fun `TC-044 a request after the one-shot ended starts a new one`() = runTest {
        val source = FakeLocationSource(highAccuracy = { delay(5_000); HI })
        val clock = clockAtT0()
        val oneShot = OneShot(source, FakeDeviceState(), LastFixCache(tmp.root), clock, backgroundScope)
        observe(oneShot.request(), clock)
        advanceTimeBy(10_000)
        runCurrent()

        source.highAccuracy = { HI.copy(lat = 7.5) }
        val second = observe(oneShot.request(), clock)
        advanceTimeBy(1_000)
        runCurrent()

        assertEquals(
            Pair(7.5, json("""{"lat":7.5,"lon":2.345678,"acc":4.5,"ts":1000000004000,"prov":"gps"}""")),
            Pair(second.report?.fix?.lat, readCache(tmp.root)),
        )
    }
}
