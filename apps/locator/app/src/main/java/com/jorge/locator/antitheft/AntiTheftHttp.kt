package com.jorge.locator.antitheft

import okhttp3.HttpUrl
import okhttp3.OkHttpClient
import okhttp3.Request
import java.io.IOException

/** `GET {api}/anti-theft-status/{device id}`; null on any failure. Blocking. */
class AntiTheftHttp(private val http: OkHttpClient) {
    fun fetch(api: HttpUrl, deviceId: String): AntiTheftState? {
        val url = api.newBuilder().addPathSegment("anti-theft-status").addPathSegment(deviceId).build()
        return try {
            http.newCall(Request.Builder().url(url).get().build()).execute().use { response ->
                if (response.code == 200) parseAntiTheftState(response.body?.string().orEmpty()) else null
            }
        } catch (e: IOException) {
            null
        }
    }
}
