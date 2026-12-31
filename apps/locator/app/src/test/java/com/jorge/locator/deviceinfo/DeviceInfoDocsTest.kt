package com.jorge.locator.deviceinfo

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class DeviceInfoDocsTest {
    private val readme = locatorFile("../README.md").readText()

    private fun scanned(): String {
        val tests = locatorFile("src/test/java/com/jorge/locator/deviceinfo").walkTopDown()
            .filter { it.isFile && it.extension == "kt" }
            .joinToString("\n") { it.readText() }
        return tests + "\n" + section()
    }

    /** The README text around the first mention of the command: the section that documents it. */
    private fun section(): String {
        val start = readme.indexOf("REQUEST_DEVICE_INFO")
        return if (start < 0) "" else readme.substring(maxOf(0, start - 1_500), minOf(readme.length, start + 1_500))
    }

    @Test
    fun `TC-124 every IMEI, ICCID, number and fingerprint is an obvious example`() {
        val text = scanned()
        val imeis = Regex("""(?<!\d)\d{15}(?!\d)""").findAll(text).map { it.value }.toSet() - IMEI
        val iccids = Regex("""(?<!\d)89\d{17}(?!\d)""").findAll(text).map { it.value }.toSet() - ICCID
        val numbers = Regex("""\+\d{8,15}(?!\d)""").findAll(text).map { it.value }
            .filterNot { it.startsWith("+1555555") }.toSet()
        val fingerprints = Regex("""(?i)(?<![0-9a-f])[0-9a-f]{64}(?![0-9a-f])""").findAll(text).map { it.value }.toSet()

        assertEquals(emptyList<String>(), (imeis + iccids + numbers + fingerprints).toList())
    }

    @Test
    fun `TC-126 the README documents the device-info command`() {
        val start = readme.indexOf("REQUEST_DEVICE_INFO")
        val section = section()
        val lower = section.lowercase()
        val missing = listOf(
            "REQUEST_DEVICE_INFO" to (start >= 0),
            "reply route" to Regex("""POST [^\s`]*/device-info/\{[^}]+\}/replies""").containsMatchIn(section),
            "battery" to lower.contains("battery"),
            "network" to lower.contains("network"),
            "operator" to lower.contains("operator"),
            "SIM" to section.contains("SIM"),
            "IMEI" to section.contains("IMEI"),
            "only when asked" to lower.contains("only when"),
            "ack ok" to section.contains("`ok`"),
        ).filterNot { it.second }.map { it.first }

        assertTrue("README lacks: $missing", missing.isEmpty())
    }
}
