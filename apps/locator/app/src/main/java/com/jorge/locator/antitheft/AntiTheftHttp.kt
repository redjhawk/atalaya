package com.jorge.locator.antitheft

import okhttp3.HttpUrl
import okhttp3.OkHttpClient

/** `GET {api}/anti-theft-status/{device}` and `POST …/activate`. Blocking. Not implemented yet. */
class AntiTheftHttp(private val http: OkHttpClient, private val timeoutMs: Long = 15_000) {
    fun status(api: HttpUrl, deviceId: String): AntiTheftReply = AntiTheftReply.Failed

    fun activate(api: HttpUrl, deviceId: String): AntiTheftReply = AntiTheftReply.Failed
}
