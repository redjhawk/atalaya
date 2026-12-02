package com.jorge.locator.queue

import java.io.File
import java.util.Locale
import java.util.UUID

/** The device id `<uuid>-<normalized name>`, generated once and stored in `dir/device-id`. */
class DeviceIdStore(private val dir: File, private val deviceName: () -> String) {
    private val file = File(dir, "device-id")

    /** The stored id, created on first use; throws `IOException` when it cannot be saved. */
    @Synchronized
    fun id(): String {
        if (file.exists()) return file.readText()
        val name = normalizeDeviceName(deviceName())
        val uuid = UUID.randomUUID().toString()
        val id = if (name.isEmpty()) uuid else "$uuid-$name"
        writeAtomically(file, id)
        return id
    }
}

fun normalizeDeviceName(name: String): String = name.lowercase(Locale.ROOT)
    .map { if (it in 'a'..'z' || it in '0'..'9') it else '-' }
    .joinToString("")
    .replace(Regex("-+"), "-")
    .trim('-')
    .take(MAX_NAME_LENGTH)
    .trimEnd('-')

private const val MAX_NAME_LENGTH = 27
