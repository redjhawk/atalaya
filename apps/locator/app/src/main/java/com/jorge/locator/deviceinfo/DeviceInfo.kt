package com.jorge.locator.deviceinfo

import com.jorge.locator.commands.DeviceInfoCommandHandler
import okhttp3.HttpUrl
import okhttp3.OkHttpClient

/**
 * The phone's state as Android gives it. Each datum is `null` when it is not available (permission missing, no SIM,
 * airplane mode); a read may also throw.
 */
interface DeviceInfoSource {
    fun batteryLevel(): Int?

    fun charging(): Boolean?

    /** `wifi` or `mobile`. */
    fun networkType(): String?

    /** `2G` to `5G`, for a mobile network. */
    fun generation(): String?

    fun operator(): String?

    fun simInserted(): Boolean?

    fun iccid(): String?

    fun number(): String?

    fun imei(): String?
}

/** The body of `POST /device-info/{device}/replies` for [requestId], valid under the contract. */
fun deviceInfoReply(requestId: Long, source: DeviceInfoSource): String = TODO("not implemented")

/** `POST {api}/device-info/{device}/replies`. Blocking; returns the status code, or `null` when there was no answer. */
class DeviceInfoHttp(private val http: OkHttpClient, private val timeoutMs: Long = 15_000) {
    fun post(api: HttpUrl, deviceId: String, body: String): Int? = TODO("not implemented")
}

/** Runs `REQUEST_DEVICE_INFO`: reads the source and posts the reply; `true` when the server took it (`200`/`201`). */
class DeviceInfo(
    private val source: DeviceInfoSource,
    private val client: DeviceInfoHttp,
    private val api: () -> HttpUrl?,
    private val deviceId: () -> String?,
) : DeviceInfoCommandHandler {
    override suspend fun reply(requestId: Long): Boolean = false
}
