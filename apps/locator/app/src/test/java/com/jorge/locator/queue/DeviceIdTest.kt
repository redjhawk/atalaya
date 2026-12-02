package com.jorge.locator.queue

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class DeviceIdTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private fun idFor(name: String): String = DeviceIdStore(tmp.newFolder()) { name }.id()

    private fun assertId(pattern: String, length: Int, name: String) {
        val id = idFor(name)
        assertTrue(
            "id '$id' for '$name'",
            Regex(pattern).matches(id) && id.length == length && DEVICE_ID_RULE.matches(id) && !id.endsWith("-"),
        )
    }

    @Test
    fun `TC-061 first id is a uuid followed by the normalized device name`() {
        assertId("^$UUID-m-vil-de-prueba$", 52, DEVICE_NAME)
    }

    @Test
    fun `TC-062 uppercase name is lowercased`() {
        assertId("^$UUID-pixel-8$", 44, "PIXEL 8")
    }

    @Test
    fun `TC-062 repeated and leading or trailing symbols collapse and are trimmed`() {
        assertId("^$UUID-hola-mundo$", 47, "  --Hola!!  Mundo--  ")
    }

    @Test
    fun `TC-062 emoji and accented characters become single dashes`() {
        assertId("^$UUID-tel-fono-ana$", 49, "Teléfono 📱 Ana")
    }

    @Test
    fun `TC-062 empty name gives the bare uuid`() {
        assertId("^$UUID$", 36, "")
    }

    @Test
    fun `TC-062 name with nothing valid gives the bare uuid`() {
        assertId("^$UUID$", 36, "ñ€@")
    }

    @Test
    fun `TC-062 long name is cut to 27 characters`() {
        assertId("^$UUID-${"a".repeat(27)}$", 64, "A".repeat(40))
    }

    @Test
    fun `TC-062 cut landing on a dash drops the trailing dash`() {
        assertId("^$UUID-abcdefghijklmnopqrstuvwxyz$", 63, "abcdefghijklmnopqrstuvwxyz -tail")
    }

    @Test
    fun `TC-063 reopened store returns the stored id even after the device name changes`() {
        val dir = tmp.newFolder()
        val first = DeviceIdStore(dir) { DEVICE_NAME }.id()
        val reopened = DeviceIdStore(dir) { "Otro Nombre" }

        assertEquals(
            listOf(true, first, first),
            listOf(Regex("^$UUID-m-vil-de-prueba$").matches(first), reopened.id(), reopened.id()),
        )
    }

    @Test
    fun `TC-063 another directory gets a different uuid`() {
        val first = idFor(DEVICE_NAME)
        val second = idFor(DEVICE_NAME)

        assertNotEquals(first.take(36), second.take(36))
    }
}
