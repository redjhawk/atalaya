package com.jorge.locator.queue

import okhttp3.HttpUrl

interface Connectivity {
    fun isAvailable(): Boolean

    /** [listener] runs, on any thread, each time the network comes back. */
    fun onAvailable(listener: () -> Unit)
}

fun interface DeviceApiAddress {
    fun current(): HttpUrl?
}
