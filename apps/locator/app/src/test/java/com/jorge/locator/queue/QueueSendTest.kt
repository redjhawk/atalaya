package com.jorge.locator.queue

import com.jorge.locator.location.T0
import kotlinx.serialization.json.jsonObject
import org.junit.Assert.assertEquals
import org.junit.Test

class QueueSendTest : QueueTestBase() {
    @Test
    fun `TC-064 batch is posted to telemetry under the device id`() = queueTest {
        val id = DeviceIdStore(dir) { DEVICE_NAME }.id()

        enqueue(R1)

        assertEquals(listOf("/telemetry/$id"), requests.map { it.path })
    }

    @Test
    fun `TC-065 report is sent at once with the values of the contract`() = queueTest {
        enqueue(R1)

        assertEquals(
            listOf(
                Triple(
                    T0,
                    json("""[{"lat":1.234567,"lon":2.345678,"acc":4.5,"ts":999999990000,"prov":"gps"}]"""),
                    json(
                        """[{"ts":1000000000000,"battery":{"level":72,"charging":false},""" +
                            """"network":{"type":"mobile","signal":-90}}]""",
                    ),
                ),
            ),
            requests.map { Triple(it.atMs, it.fixes.withoutIds(), it.samples.withoutIds()) },
        )
    }

    @Test
    fun `TC-065 fix and sample carry exactly the keys of the contract`() = queueTest {
        enqueue(R1)

        assertEquals(
            listOf(setOf("id", "lat", "lon", "acc", "ts", "prov"), setOf("id", "ts", "battery", "network")),
            requests.flatMap { it.fixes + it.samples }.map { it.keys },
        )
    }

    @Test
    fun `TC-065 confirmed report leaves the queue and sets the last confirmed batch`() = queueTest {
        enqueue(R1)

        assertEquals(Pair(0, 1_000_000_000_000L), Pair(count(), queue.lastConfirmedMs()))
    }

    @Test
    fun `TC-066 report without fix enters as one element`() = queueTest {
        address.url = null

        enqueue(R2)

        assertEquals(1, count())
    }

    @Test
    fun `TC-066 report without fix sends only its sample and none network has no signal`() = queueTest {
        address.url = null
        enqueue(R2)
        address.url = server.url("/")

        enqueue(R3)

        assertEquals(
            listOf(
                Pair(
                    json("""[{"lat":-1.5,"lon":-2.5,"acc":20.0,"ts":1000000002000,"prov":"network"}]"""),
                    json(
                        """[{"ts":1000000001000,"battery":{"level":33,"charging":true},""" +
                            """"network":{"type":"wifi","signal":-60}},""" +
                            """{"ts":1000000002000,"battery":{"level":50,"charging":false},""" +
                            """"network":{"type":"none"}}]""",
                    ),
                ),
            ),
            requests.map { Pair(it.fixes.withoutIds(), it.samples.withoutIds()) },
        )
    }

    @Test
    fun `TC-067 without address nothing is ever attempted`() = queueTest {
        address.url = null
        enqueue(R1, R2)
        loseNetwork()
        networkComesBack()

        at(T0 + DAY)

        assertEquals(Pair(0, 3), Pair(requests.size, count()))
    }

    @Test
    fun `TC-068 report enters the queue without network`() = queueTest {
        loseNetwork()

        enqueue(R1)

        assertEquals(Pair(0, 2), Pair(requests.size, count()))
    }

    @Test
    fun `TC-069 client ids are unique and valid across a restart`() = queueTest {
        loseNetwork()
        enqueue(*Array(1000) { report(ts = T0 - it) })
        reopen()
        enqueue(*Array(1000) { report(ts = T0 - 1000 - it) })

        networkComesBack()

        val fixIds = requests.flatMap { it.fixIds }
        val sampleIds = requests.flatMap { it.sampleIds }
        assertEquals(
            Triple(2000, 2000, true),
            Triple(
                fixIds.toSet().size,
                sampleIds.toSet().size,
                (fixIds + sampleIds).all { CLIENT_ID_RULE.matches(it) },
            ),
        )
    }

    @Test
    fun `TC-070 concurrent enqueues keep every element with distinct ids`() = queueTest {
        loseNetwork()
        val threads = (0 until 2).map { t ->
            Thread { repeat(100) { i -> sender.enqueue(report(ts = T0 - (t * 1000L + i))) } }
        }
        threads.forEach { it.start() }
        threads.forEach { it.join() }
        val before = count()

        networkComesBack()

        assertEquals(
            Triple(400, 200, 200),
            Triple(
                before,
                requests.flatMap { it.fixIds }.toSet().size,
                requests.flatMap { it.sampleIds }.toSet().size,
            ),
        )
    }

    @Test
    fun `TC-071 queue keeps its elements after reopening`() = queueTest {
        responses.otherwise = status(503)
        enqueue(R1)
        enqueue(R2)
        responses.otherwise = echo
        loseNetwork()

        reopen()

        assertEquals(3, count())
    }

    @Test
    fun `TC-071 reopened queue resends the same ids and values`() = queueTest {
        responses.otherwise = status(503)
        enqueue(R1)
        enqueue(R2)
        val failed = requests.lastOrNull()
        responses.otherwise = echo
        loseNetwork()
        reopen()

        networkComesBack()

        val resent = requests.lastOrNull()
        assertEquals(
            Triple(3, failed?.fixes, failed?.samples),
            Triple(requests.size, resent?.fixes, resent?.samples),
        )
    }

    @Test
    fun `TC-072 every file the locator creates is inside the files directory`() = queueTest {
        loseNetwork()

        enqueue(R1)

        assertEquals(
            Pair(listOf("files"), true),
            Pair(tmp.root.list()!!.toList(), dir.walk().any { it.isFile }),
        )
    }

    @Test
    fun `TC-073 no wifi name is stored or sent`() = queueTest {
        loseNetwork()
        enqueue(R2)
        reopen()
        val stored = dir.walk().filter { it.isFile }.map { it.readText() }.toList()

        networkComesBack()

        assertEquals(
            Triple(false, false, listOf(setOf("type", "signal"))),
            Triple(
                stored.any { "EXAMPLE-SSID" in it },
                requests.any { "EXAMPLE-SSID" in it.body.toString() },
                requests.flatMap { it.samples }.map { it.getValue("network").jsonObject.keys },
            ),
        )
    }
}
