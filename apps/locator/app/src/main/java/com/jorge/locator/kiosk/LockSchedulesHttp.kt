package com.jorge.locator.kiosk

import okhttp3.HttpUrl
import okhttp3.OkHttpClient
import okhttp3.Request
import java.io.IOException

/** `GET {api}/lock-schedules/{device id}`; null on any failure. Blocking. */
class LockSchedulesHttp(private val http: OkHttpClient) {
    fun fetch(api: HttpUrl, deviceId: String): List<LockSchedule>? {
        val url = api.newBuilder().addPathSegment("lock-schedules").addPathSegment(deviceId).build()
        return try {
            http.newCall(Request.Builder().url(url).get().build()).execute().use { response ->
                if (response.code == 200) parseSchedules(response.body?.string().orEmpty()) else null
            }
        } catch (e: IOException) {
            null
        }
    }
}
