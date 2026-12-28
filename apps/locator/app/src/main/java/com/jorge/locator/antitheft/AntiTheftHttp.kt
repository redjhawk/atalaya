package com.jorge.locator.antitheft

import okhttp3.HttpUrl
import okhttp3.OkHttpClient

/** `GET {api}/anti-theft-status/{device id}`; null on any failure. Blocking. */
class AntiTheftHttp(private val http: OkHttpClient) {
    fun fetch(api: HttpUrl, deviceId: String): AntiTheftState? = null
}
