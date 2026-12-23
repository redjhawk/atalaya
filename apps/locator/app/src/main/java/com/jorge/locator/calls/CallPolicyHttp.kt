package com.jorge.locator.calls

import okhttp3.HttpUrl
import okhttp3.OkHttpClient
import okhttp3.Request
import java.io.IOException

/** `GET {api}/policies/{device id}/call`; null on any failure. Blocking. */
class CallPolicyHttp(private val http: OkHttpClient) {
    fun fetch(api: HttpUrl, deviceId: String): CallPolicy? {
        val url = api.newBuilder().addPathSegment("policies").addPathSegment(deviceId).addPathSegment("call").build()
        return try {
            http.newCall(Request.Builder().url(url).get().build()).execute().use { response ->
                if (response.code == 200) parseCallPolicy(response.body?.string().orEmpty()) else null
            }
        } catch (e: IOException) {
            null
        }
    }
}
