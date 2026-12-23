package com.jorge.locator.kiosk

import kotlinx.coroutines.runBlocking
import okhttp3.HttpUrl
import okhttp3.OkHttpClient
import okhttp3.mockwebserver.Dispatcher
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import okhttp3.mockwebserver.RecordedRequest
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.util.concurrent.CountDownLatch
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread

/** Fetching the schedules on start and on reload, against a local server. */
class KioskSyncTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private val server = MockWebServer()
    private val answers = LinkedBlockingQueue<MockResponse>()
    private val requests = LinkedBlockingQueue<RecordedRequest>()
    private val http = OkHttpClient()

    /** Holds every answer until it is opened. */
    private var gate = CountDownLatch(0)

    init {
        server.dispatcher = object : Dispatcher() {
            override fun dispatch(request: RecordedRequest): MockResponse {
                requests += request
                gate.await(5, TimeUnit.SECONDS)
                return answers.poll() ?: MockResponse().setResponseCode(404)
            }
        }
        server.start()
    }

    @After
    fun stop() {
        gate.countDown()
        http.dispatcher.executorService.shutdown()
        http.connectionPool.evictAll()
        server.shutdown()
    }

    private val api: HttpUrl = server.url("/")

    private fun kiosk(rig: KioskRig, url: HttpUrl = api) = Kiosk(rig.controller) { LockSchedulesHttp(http).fetch(url, DEVICE) }

    private fun body(json: String) = schedulesBody(json)

    private val NOON = """{"schedules":[{"days":["mon"],"start":"12:00","end":"13:00","enabled":true}]}"""

    @Test
    fun `TC-022 the stored schedules apply before the server answers and the new set replaces them`() {
        val rig = KioskRig(tmp.root, "2026-01-05T10:30")
        rig.store(S("mon", "10:00", "11:00"))
        gate = CountDownLatch(1)
        answers += body(NOON)

        val started = thread { runBlocking { kiosk(rig).onServiceStarted() } }
        requests.poll(5, TimeUnit.SECONDS) ?: error("no request")
        val beforeAnswer = rig.visible
        gate.countDown()
        started.join(5_000)
        val afterAnswer = rig.visible

        rig.at("2026-01-05T12:30")
        rig.recreate()
        rig.controller.reevaluate()

        assertEquals(listOf(true, false, true), listOf(beforeAnswer, afterAnswer, rig.visible))
    }

    @Test
    fun `TC-023 without network, enrolment or a 200 the stored schedules stay in force and on disk`() {
        val dead = MockWebServer().also { it.start() }.let { s -> s.url("/").also { s.shutdown() } }
        val starts = listOf<(KioskRig) -> Kiosk>(
            { kiosk(it, dead) },
            { Kiosk(it.controller) { null } },
            {
                answers += MockResponse().setResponseCode(404)
                kiosk(it)
            },
            {
                answers += MockResponse().setResponseCode(500)
                kiosk(it)
            },
        )

        val outcomes = starts.mapIndexed { i, start ->
            val rig = KioskRig(tmp.newFolder("case$i"), "2026-01-05T10:30")
            rig.store(S("mon", "10:00", "11:00"))
            runBlocking { start(rig).onServiceStarted() }
            val now = rig.visible
            rig.recreate()
            rig.controller.reevaluate()
            now to rig.visible
        }

        assertEquals(List(4) { true to true }, outcomes)
    }

    @Test
    fun `TC-024 the start asks for this device's schedules`() {
        val rig = KioskRig(tmp.root, "2026-01-05T10:30")

        runBlocking { kiosk(rig).onServiceStarted() }
        val request = requests.poll(5, TimeUnit.SECONDS)

        assertEquals("GET /lock-schedules/device-test-1", "${request?.method} ${request?.path}")
    }

    @Test
    fun `TC-027 a different set on start ends the order in force`() {
        val rig = KioskRig(tmp.root, "2026-01-05T23:00")
        rig.store(S("daily", "22:00", "07:00"))
        rig.controller.unlock()
        answers += body("""{"schedules":[{"days":["mon","tue","wed","thu","fri","sat","sun"],"start":"22:00","end":"06:00","enabled":true}]}""")

        runBlocking { kiosk(rig).onServiceStarted() }

        assertEquals(true, rig.visible)
    }

    @Test
    fun `TC-027 an identical set on start keeps the order in force`() {
        val rig = KioskRig(tmp.root, "2026-01-05T23:00")
        rig.store(S("daily", "22:00", "07:00"))
        rig.controller.unlock()
        answers += body("""{"schedules":[{"days":["mon","tue","wed","thu","fri","sat","sun"],"start":"22:00","end":"07:00","enabled":true}]}""")

        runBlocking { kiosk(rig).onServiceStarted() }
        val unlocked = rig.visible
        // The order then ends at the next boundary as usual.
        val nextNight = rig.reach("2026-01-06T22:00")

        assertEquals(false to true, unlocked to nextNight)
    }

    @Test
    fun `TC-029 a 200 with an empty set is stored and leaves the kiosk normal`() {
        val rig = KioskRig(tmp.root, "2026-01-05T10:30")
        rig.store(S("mon", "10:00", "11:00"))
        answers += body("""{"schedules":[]}""")

        val ok = runBlocking { kiosk(rig).reloadSchedules() }
        val now = rig.visible
        rig.recreate()
        rig.controller.reevaluate()

        assertEquals(listOf(true, false, false), listOf(ok, now, rig.visible))
    }

    @Test
    fun `TC-029 a non-200 never overwrites the stored set`() {
        val rig = KioskRig(tmp.root, "2026-01-05T10:30")
        rig.store(S("mon", "10:00", "11:00"))
        answers += MockResponse().setResponseCode(503)

        val ok = runBlocking { kiosk(rig).reloadSchedules() }
        rig.recreate()
        rig.controller.reevaluate()

        assertEquals(false to true, ok to rig.visible)
    }

    @Test
    fun `TC-029 a body that is not the schedules shape is a failed fetch`() {
        val rig = KioskRig(tmp.root, "2026-01-05T10:30")
        rig.store(S("mon", "10:00", "11:00"))
        answers += body("""{"schedules":[{"days":["mon"],"start":"10:00","end":"10:00","enabled":true}]}""")

        val ok = runBlocking { kiosk(rig).reloadSchedules() }
        rig.recreate()
        rig.controller.reevaluate()

        assertEquals(false to true, ok to rig.visible)
    }
}
