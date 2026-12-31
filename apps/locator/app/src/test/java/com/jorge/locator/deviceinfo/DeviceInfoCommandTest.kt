package com.jorge.locator.deviceinfo

import com.jorge.locator.commands.AntiTheftCommandHandler
import com.jorge.locator.commands.ChannelState
import com.jorge.locator.commands.CommandExecutor
import com.jorge.locator.commands.CommandJson
import com.jorge.locator.commands.ServerSide
import com.jorge.locator.commands.WireCommand
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.SocketPolicy
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger

/** `REQUEST_DEVICE_INFO` through the real command channel, against a local device API. */
class DeviceInfoCommandTest {
    private val ok12 = """{"id":12,"status":"ok"}"""
    private val error12 = """{"id":12,"status":"error"}"""

    private val fullReply =
        """{"request_id":9,"battery":{"level":57,"charging":true},"network":{"type":"mobile","generation":"4G"},""" +
            """"operator":"Operador de ejemplo","sim":{"inserted":true,"iccid":"8900000000000000000",""" +
            """"number":"+15555550101"},"imei":"000000000000000"}"""

    // A. The command.

    @Test
    fun `TC-101 the contract example decodes with its request id`() {
        val command = CommandJson.decodeFromString<WireCommand>(deviceInfoCommand())

        assertEquals(
            listOf<Any?>(12L, "REQUEST_DEVICE_INFO", JsonPrimitive(9), "sent", 1_700_000_000_000L),
            listOf(command.id, command.type, command.requestId, command.status, command.createdAt),
        )
    }

    @Test
    fun `TC-101 a pending command with an unknown extra field decodes`() {
        val text = """{"id":12,"type":"REQUEST_DEVICE_INFO","request_id":9,"status":"pending",""" +
            """"created_at":1700000000000,"extra":"ignored"}"""

        val command = CommandJson.decodeFromString<WireCommand>(text)

        assertEquals(listOf<Any?>(JsonPrimitive(9), "pending"), listOf(command.requestId, command.status))
    }

    @Test
    fun `TC-101 other commands decode without a request id`() {
        val ids = listOf("REQUEST_LOCATION", "LOCK", "UPDATE_CALL_POLICY", "RELOAD_ANTI_THEFT").map {
            CommandJson.decodeFromString<WireCommand>(otherCommand(5, it)).requestId
        }

        assertEquals(listOf(null, null, null, null), ids)
    }

    @Test
    fun `TC-102 a command pushed on the socket is answered and acked`() = infoTest {
        val (side, socket) = connect()

        socket.send(deviceInfoCommand())

        assertEquals(listOf(ok12, 1, 9), listOf(side.nextMessage(), api.replies.size, requestIdOf(0)))
    }

    @Test
    fun `TC-102 a pending command from the list is answered and acked`() = infoTest {
        api.pendingAnswers += MockResponse().setBody("""{"commands":[${deviceInfoCommand(status = "pending")}]}""")

        val (side, _) = connect()

        assertEquals(listOf(ok12, 1), listOf(side.nextMessage(), api.replies.size))
    }

    @Test
    fun `TC-103 the same command by the list and the socket is answered once`() = infoTest {
        api.pendingAnswers += MockResponse().setBody("""{"commands":[${deviceInfoCommand(status = "pending")}]}""")
        val (side, socket) = connect()
        socket.send(deviceInfoCommand())

        val first = side.nextMessage()
        val second = side.received.poll(500, TimeUnit.MILLISECONDS)

        assertEquals(listOf(ok12, 1), listOf(first, api.replies.size))
        if (second != null) assertEquals(ok12, second)
    }

    @Test
    fun `TC-103 a command already done is only acked again`() = infoTest {
        val (side, socket) = connect()
        socket.send(deviceInfoCommand())
        side.nextMessage()

        socket.send(deviceInfoCommand())

        assertEquals(listOf(ok12, 1), listOf(side.nextMessage(), api.replies.size))
    }

    @Test
    fun `TC-104 an invalid request id is acked error without a reply`() = infoTest {
        val (side, socket) = connect()
        val values = listOf("0", "-1", "null", "\"9\"", "9.5")

        val acked = values.mapIndexed { i, value ->
            socket.send(deviceInfoCommand(id = 40L + i, requestId = value))
            side.nextMessage()
        }

        assertEquals(
            listOf(values.indices.map { """{"id":${40 + it},"status":"error"}""" }, 0),
            listOf(acked, api.replies.size),
        )
    }

    @Test
    fun `TC-104 a command without request id is acked error without a reply`() = infoTest {
        val (side, socket) = connect()

        socket.send(otherCommand(12, "REQUEST_DEVICE_INFO"))

        assertEquals(listOf(error12, 0), listOf(side.nextMessage(), api.replies.size))
    }

    @Test
    fun `TC-104 after an invalid command the channel still carries out a location request`() = infoTest {
        val (side, socket) = connect()
        socket.send(deviceInfoCommand(requestId = "0"))
        side.nextMessage()

        socket.send(otherCommand(30, "REQUEST_LOCATION"))

        assertEquals(listOf("""{"id":30,"status":"ok"}""", 1), listOf(side.nextMessage(), fixes.get()))
    }

    // B. The reply.

    @Test
    fun `TC-105 the reply is posted once to the device route with the data as read`() = infoTest {
        val (side, socket) = connect()

        socket.send(deviceInfoCommand())
        side.nextMessage()

        assertEquals(
            listOf(listOf("POST $REPLIES_PATH"), normalized(fullReply)),
            listOf(api.replies.map { "${it.method} ${it.path}" }, normalized(api.replyBodies.single())),
        )
    }

    @Test
    fun `TC-105 the reply is JSON sent through the shared client`() = infoTest {
        val (side, socket) = connect()

        socket.send(deviceInfoCommand())
        side.nextMessage()

        val request = api.replies.single()
        assertEquals(
            listOf(true, IDENTITY_VALUE),
            listOf(
                request.getHeader("Content-Type").orEmpty().startsWith("application/json"),
                request.getHeader(IDENTITY_HEADER),
            ),
        )
    }

    @Test
    fun `TC-105 the ack is ok when the reply was stored`() = infoTest {
        val (side, socket) = connect()

        socket.send(deviceInfoCommand())

        assertEquals(ok12, side.nextMessage())
    }

    @Test
    fun `TC-106 wifi without SIM is posted with only what the contract allows`() = infoTest {
        source.apply {
            batteryLevel = 0
            charging = false
            networkType = "wifi"
            generation = null
            operator = null
            simInserted = false
            iccid = null
            number = null
        }
        val (side, socket) = connect()

        socket.send(deviceInfoCommand())
        side.nextMessage()

        assertEquals(
            normalized(
                """{"request_id":9,"battery":{"level":0,"charging":false},"network":{"type":"wifi",""" +
                    """"generation":null},"operator":null,"sim":{"inserted":false,"iccid":null,"number":null},""" +
                    """"imei":"000000000000000"}""",
            ),
            normalized(api.replyBodies.single()),
        )
    }

    @Test
    fun `TC-108 with nothing available the reply is still posted and acked ok`() = infoTest {
        source.apply {
            batteryLevel = null
            charging = null
            networkType = null
            generation = null
            operator = null
            simInserted = null
            iccid = null
            number = null
            imei = null
        }
        val (side, socket) = connect()

        socket.send(deviceInfoCommand())

        assertEquals(listOf(ok12, normalized("""{"request_id":9}""")), listOf(side.nextMessage(), bodyOf(0)))
    }

    // C. Reply status to ack.

    @Test
    fun `TC-110 an already answered request acks ok`() = infoTest {
        api.replyAnswers += stored(200).setBody(STORED_REPLY.replace("\"id\":4", "\"id\":5"))
        val (side, socket) = connect()

        socket.send(deviceInfoCommand())

        assertEquals(ok12, side.nextMessage())
    }

    @Test
    fun `TC-111 every refusal acks error after a single post`() {
        val answers = listOf(
            plain(400, "invalid reply\n"),
            plain(404, "request not found\n"),
            plain(409, "status conflict\n"),
            plain(401, "unauthorized\n"),
            plain(503, "database unavailable\n"),
            plain(500, "not the contract's text"),
        )

        val results = answers.map { answer ->
            infoTest {
                api.replyAnswers += answer
                val (side, socket) = connect()
                socket.send(deviceInfoCommand())
                val ack = side.nextMessage()
                Thread.sleep(200)
                ack to api.replies.size
            }
        }

        assertEquals(answers.map { error12 to 1 }, results)
    }

    @Test
    fun `TC-112 an unreachable device API acks error and the channel stays up`() = infoTest {
        refuseReplies()
        val (side, socket) = connect()

        socket.send(deviceInfoCommand())
        val ack = side.nextMessage()
        socket.send(otherCommand(30, "REQUEST_LOCATION"))

        assertEquals(listOf(error12, """{"id":30,"status":"ok"}"""), listOf(ack, side.nextMessage()))
    }

    @Test
    fun `TC-112 a device API that does not answer in time acks error`() = infoTest(timeoutMs = 300) {
        api.replyAnswers += MockResponse().setSocketPolicy(SocketPolicy.NO_RESPONSE)
        val (side, socket) = connect()

        socket.send(deviceInfoCommand())

        assertEquals(error12, side.messageWithin(10))
    }

    @Test
    fun `TC-112 with the socket gone the error ack goes by HTTP`() = infoTest {
        val gate = CountDownLatch(1)
        val started = CountDownLatch(1)
        api.replyAnswers += plain(503, "database unavailable\n")
        val held = object : DeviceInfoSource by source {
            override fun batteryLevel(): Int? {
                started.countDown()
                gate.await(5, TimeUnit.SECONDS)
                return source.batteryLevel()
            }
        }
        channel.deviceInfo = DeviceInfo(held, client, { replyUrl }, { replyDevice })
        val (_, socket) = connect()

        socket.send(deviceInfoCommand())
        assertTrue(started.await(5, TimeUnit.SECONDS))
        socket.close(1001, null)
        waitFor { channel.state != ChannelState.CONNECTED }
        gate.countDown()

        assertEquals(error12, api.nextAck())
    }

    @Test
    fun `TC-113 a redelivered command after an error repeats error without posting`() = infoTest {
        api.replyAnswers += plain(503, "database unavailable\n")
        val (side, socket) = connect()
        socket.send(deviceInfoCommand())
        side.nextMessage()

        socket.send(deviceInfoCommand())

        assertEquals(listOf(error12, 1), listOf(side.nextMessage(), api.replies.size))
    }

    @Test
    fun `TC-114 the socket ack has exactly id and status`() = infoTest {
        val (side, socket) = connect()

        socket.send(deviceInfoCommand())

        val ack = Json.parseToJsonElement(side.nextMessage()!!).jsonObject
        assertEquals(setOf("id", "status"), ack.keys)
    }

    @Test
    fun `TC-114 with the socket closed the ack is posted to the ack route`() = infoTest {
        val gate = CountDownLatch(1)
        val started = CountDownLatch(1)
        val held = object : DeviceInfoSource by source {
            override fun imei(): String? {
                started.countDown()
                gate.await(5, TimeUnit.SECONDS)
                return source.imei()
            }
        }
        channel.deviceInfo = DeviceInfo(held, client, { replyUrl }, { replyDevice })
        val (_, socket) = connect()

        socket.send(deviceInfoCommand())
        assertTrue(started.await(5, TimeUnit.SECONDS))
        socket.close(1001, null)
        waitFor { channel.state != ChannelState.CONNECTED }
        gate.countDown()

        assertEquals(listOf(ok12, "POST /commands/dev-a/ack"), listOf(api.nextAck(), api.all.last { it.endsWith("/ack") }))
    }

    // D. Identity and the request.

    @Test
    fun `TC-115 without a device id no request is made and the reply fails`() = infoTest {
        replyDevice = null

        val carried = runBlocking { handler.reply(9) }

        assertEquals(listOf(false, 0), listOf(carried, api.replies.size))
    }

    @Test
    fun `TC-115 without an API address no request is made and the reply fails`() = infoTest {
        replyUrl = null

        val carried = runBlocking { handler.reply(9) }

        assertEquals(listOf(false, 0), listOf(carried, api.replies.size))
    }

    @Test
    fun `TC-115 a direct reply with enrolment posts and succeeds`() = infoTest {
        val carried = runBlocking { handler.reply(9) }

        assertEquals(listOf(true, 1), listOf(carried, api.replies.size))
    }

    @Test
    fun `TC-116 the reply carries no token and no device id header`() = infoTest {
        val (side, socket) = connect()

        socket.send(deviceInfoCommand())
        side.nextMessage()

        val names = api.replies.single().headers.names().map { it.lowercase() }
        assertFalse(names.any { it == "authorization" || it.contains("device") || it.contains("token") })
    }

    @Test
    fun `TC-117 two commands post two replies with their own request ids`() = infoTest {
        val (side, socket) = connect()

        socket.send(deviceInfoCommand(id = 12, requestId = "9"))
        val first = side.nextMessage()
        socket.send(deviceInfoCommand(id = 13, requestId = "10"))
        val second = side.nextMessage()

        assertEquals(
            listOf(ok12, """{"id":13,"status":"ok"}""", listOf(9, 10)),
            listOf(first, second, listOf(requestIdOf(0), requestIdOf(1))),
        )
    }

    // E. What it must not do.

    @Test
    fun `TC-118 a device-info command makes no fix and no telemetry`() = infoTest {
        val (side, socket) = connect()

        socket.send(deviceInfoCommand())
        side.nextMessage()

        assertEquals(
            listOf(0, emptyList<String>()),
            listOf(fixes.get(), api.all.filter { it.contains("/telemetry/") }),
        )
    }

    @Test
    fun `TC-119 without a device-info command nothing is ever posted to the reply route`() = infoTest {
        val reloads = AtomicInteger()
        channel.antiTheft = object : AntiTheftCommandHandler {
            override suspend fun reload(): Boolean {
                reloads.incrementAndGet()
                return true
            }
        }
        val (side, socket) = connect()

        socket.send(otherCommand(30, "RELOAD_ANTI_THEFT"))
        side.nextMessage()
        socket.send(otherCommand(31, "REQUEST_LOCATION"))
        side.nextMessage()
        Thread.sleep(200)

        assertEquals(
            listOf(1, 1, emptyList<String>()),
            listOf(reloads.get(), fixes.get(), api.all.filter { it.contains("/device-info/") }),
        )
    }

    @Test
    fun `TC-120 a device-info command touches only the reply and ack routes`() = infoTest {
        val (side, socket) = connect()

        socket.send(deviceInfoCommand())
        side.nextMessage()
        Thread.sleep(200)

        assertEquals(
            listOf("GET /ws/dev-a", "GET /commands/dev-a", "POST $REPLIES_PATH"),
            api.all.toList(),
        )
    }

    @Test
    fun `TC-121 a source that throws everywhere still posts a reply and acks ok`() = infoTest {
        source.throwEverything = true
        val (side, socket) = connect()

        socket.send(deviceInfoCommand())

        assertEquals(listOf(ok12, normalized("""{"request_id":9}""")), listOf(side.nextMessage(), bodyOf(0)))
    }

    @Test
    fun `TC-122 a device-info command does not wait for a location in progress`() = infoTest {
        val gate = CountDownLatch(1)
        executor = CommandExecutor {
            gate.await(5, TimeUnit.SECONDS)
            true
        }
        val (side, socket) = connect()

        socket.send(otherCommand(30, "REQUEST_LOCATION"))
        socket.send(deviceInfoCommand())
        val first = side.nextMessage()
        gate.countDown()

        assertEquals(listOf(ok12, """{"id":30,"status":"ok"}"""), listOf(first, side.nextMessage()))
    }

    // F. Unknown type.

    @Test
    fun `TC-123 an unknown type is acked error without a reply`() = infoTest {
        val (side, socket) = connect()

        socket.send("""{"id":12,"type":"REQUEST_DEVICE_INFO_V2","request_id":9,"status":"sent","created_at":1700000000000}""")

        assertEquals(listOf(error12, 0, 0), listOf(side.nextMessage(), api.replies.size, source.reads.get()))
    }

    // G. No copy kept.

    @Test
    fun `TC-125 the device keeps no copy of the SIM data`() = infoTest {
        val (side, socket) = connect()
        socket.send(deviceInfoCommand())
        side.nextMessage()
        channel.stop()

        val kept = dir.walkTopDown().filter { it.isFile }.joinToString("\n") { it.readText() }

        assertFalse(listOf(IMEI, ICCID, NUMBER).any { kept.contains(it) })
    }

    @Test
    fun `TC-125 the reply was sent with the SIM data`() = infoTest {
        val (side, socket) = connect()
        socket.send(deviceInfoCommand())
        side.nextMessage()

        assertTrue(listOf(IMEI, ICCID, NUMBER).all { api.replyBodies.single().contains(it) })
    }

    private fun InfoRig.bodyOf(index: Int) = normalized(api.replyBodies[index])

    private fun InfoRig.requestIdOf(index: Int): Int? =
        (bodyOf(index).jsonObject["request_id"] as? JsonPrimitive)?.content?.toInt()

    private fun ServerSide.messageWithin(seconds: Long): String? = received.poll(seconds, TimeUnit.SECONDS)
}
