package com.jorge.locator.deviceinfo

import kotlinx.serialization.json.JsonObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** The reply body built from the source (contract table of `POST /device-info/{device}/replies`). */
class DeviceInfoReplyTest {
    private fun body(source: FakeSource, requestId: Long = 9) = normalized(deviceInfoReply(requestId, source))

    private fun expect(json: String) = normalized(json)

    private val full =
        """{"request_id":9,"battery":{"level":57,"charging":true},"network":{"type":"mobile","generation":"4G"},""" +
            """"operator":"Operador de ejemplo","sim":{"inserted":true,"iccid":"8900000000000000000",""" +
            """"number":"+15555550101"},"imei":"000000000000000"}"""

    @Test
    fun `TC-105 every datum read is sent complete`() {
        assertEquals(expect(full), body(FakeSource()))
    }

    @Test
    fun `TC-106 wifi, no SIM and an empty battery not charging`() {
        val source = FakeSource(
            batteryLevel = 0,
            charging = false,
            networkType = "wifi",
            generation = null,
            operator = null,
            simInserted = false,
            iccid = null,
            number = null,
        )

        assertEquals(
            expect(
                """{"request_id":9,"battery":{"level":0,"charging":false},"network":{"type":"wifi"},""" +
                    """"sim":{"inserted":false},"imei":"000000000000000"}""",
            ),
            body(source),
        )
    }

    @Test
    fun `TC-106 iccid and number are never sent with a SIM not inserted`() {
        val source = FakeSource(simInserted = false)

        assertEquals(
            expect(
                """{"request_id":9,"battery":{"level":57,"charging":true},"network":{"type":"mobile",""" +
                    """"generation":"4G"},"operator":"Operador de ejemplo","sim":{"inserted":false},""" +
                    """"imei":"000000000000000"}""",
            ),
            body(source),
        )
    }

    @Test
    fun `TC-107 battery level 100 is sent`() {
        assertEquals(expect("""{"level":100,"charging":true}"""), batteryOf(FakeSource(batteryLevel = 100)))
    }

    @Test
    fun `TC-107 battery level 101 is not sent`() {
        assertEquals(expect("""{"charging":true}"""), batteryOf(FakeSource(batteryLevel = 101)))
    }

    @Test
    fun `TC-107 battery level -1 is not sent`() {
        assertEquals(expect("""{"charging":true}"""), batteryOf(FakeSource(batteryLevel = -1)))
    }

    @Test
    fun `TC-107 an empty operator is not sent`() {
        assertEquals(null, field(FakeSource(operator = ""), "operator"))
    }

    @Test
    fun `TC-107 an operator of 65 characters is not sent`() {
        assertEquals(null, field(FakeSource(operator = "a".repeat(65)), "operator"))
    }

    @Test
    fun `TC-107 an operator of 64 characters is sent`() {
        assertEquals("\"${"a".repeat(64)}\"", field(FakeSource(operator = "a".repeat(64)), "operator"))
    }

    @Test
    fun `TC-107 an operator of 64 characters with a non-ASCII letter is sent`() {
        val operator = "ñ" + "a".repeat(63)
        assertEquals("\"$operator\"", field(FakeSource(operator = operator), "operator"))
    }

    @Test
    fun `TC-107 an IMEI of 33 characters is not sent`() {
        assertEquals(null, field(FakeSource(imei = "0".repeat(33)), "imei"))
    }

    @Test
    fun `TC-107 an IMEI of 32 characters is sent`() {
        assertEquals("\"${"0".repeat(32)}\"", field(FakeSource(imei = "0".repeat(32)), "imei"))
    }

    @Test
    fun `TC-107 an ICCID or number of 33 characters is not sent, of 32 is`() {
        val long = FakeSource(iccid = "8".repeat(33), number = "5".repeat(33))
        val limit = FakeSource(iccid = "8".repeat(32), number = "5".repeat(32))

        assertEquals(
            listOf(expect("""{"inserted":true}"""), expect("""{"inserted":true,"iccid":"${"8".repeat(32)}","number":"${"5".repeat(32)}"}""")),
            listOf(simOf(long), simOf(limit)),
        )
    }

    @Test
    fun `TC-107 an unknown generation is not sent`() {
        assertEquals(expect("""{"type":"mobile"}"""), networkOf(FakeSource(generation = "6G")))
    }

    @Test
    fun `TC-107 a generation is never sent with wifi`() {
        assertEquals(expect("""{"type":"wifi"}"""), networkOf(FakeSource(networkType = "wifi", generation = "4G")))
    }

    @Test
    fun `TC-107 an unknown network type is not sent`() {
        assertEquals(null, networkOf(FakeSource(networkType = "ethernet", generation = null)))
    }

    @Test
    fun `TC-108 with no datum available only the request id is sent`() {
        assertEquals(expect("""{"request_id":9}"""), body(FakeSource.nothing()))
    }

    @Test
    fun `TC-108 one datum unavailable leaves only that one out`() {
        assertEquals(
            expect(full.replace(""","imei":"000000000000000"""", "")),
            body(FakeSource(imei = null)),
        )
    }

    @Test
    fun `TC-108 one datum throwing leaves only that one out`() {
        val source = FakeSource().apply { throwing += "operator" }

        assertEquals(expect(full.replace(""""operator":"Operador de ejemplo",""", "")), body(source))
    }

    @Test
    fun `TC-121 a source that throws on every read gives the request id alone`() {
        val source = FakeSource().apply { throwEverything = true }

        assertEquals(expect("""{"request_id":9}"""), body(source))
    }

    @Test
    fun `TC-109 the largest reply is well under 64 KiB`() {
        val source = FakeSource(
            operator = "ñ".repeat(64),
            iccid = "8".repeat(32),
            number = "5".repeat(32),
            imei = "0".repeat(32),
        )

        val size = deviceInfoReply(9_999_999_999L, source).toByteArray(Charsets.UTF_8).size

        assertTrue("reply is $size bytes", size < 1024)
    }

    @Test
    fun `TC-117 the request id is echoed`() {
        assertEquals(
            listOf("9", "10"),
            listOf(field(FakeSource(), "request_id", 9), field(FakeSource(), "request_id", 10)),
        )
    }

    private fun field(source: FakeSource, name: String, requestId: Long = 9): String? =
        (body(source, requestId) as JsonObject)[name]?.toString()

    private fun part(source: FakeSource, name: String) = (body(source) as JsonObject)[name]

    private fun batteryOf(source: FakeSource) = part(source, "battery")

    private fun networkOf(source: FakeSource) = part(source, "network")

    private fun simOf(source: FakeSource) = part(source, "sim")
}
