package com.jorge.locator.service

import com.jorge.locator.queue.DeviceApiAddress
import okhttp3.HttpUrl

/** No device API address reaches the device yet (#29), so nothing is sent. */
object UnprovisionedDeviceApi : DeviceApiAddress {
    override fun current(): HttpUrl? = null
}
