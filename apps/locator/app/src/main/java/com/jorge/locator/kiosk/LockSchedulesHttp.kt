package com.jorge.locator.kiosk

import okhttp3.HttpUrl
import okhttp3.OkHttpClient

/** `GET {api}/lock-schedules/{device id}`; null on any failure. Blocking. */
class LockSchedulesHttp(private val http: OkHttpClient) {
    fun fetch(api: HttpUrl, deviceId: String): List<LockSchedule>? = null
}
