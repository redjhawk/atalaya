package com.jorge.locator.queue

import java.io.File

/** The device id `<uuid>-<normalized name>`, generated once and stored in `dir/device-id`. */
class DeviceIdStore(private val dir: File, private val deviceName: () -> String) {
    @Synchronized
    fun id(): String = ""
}

fun normalizeDeviceName(name: String): String = ""
