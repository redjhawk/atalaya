package com.jorge.locator.alerts

import okhttp3.HttpUrl
import okhttp3.OkHttpClient

/** `GET {api}/anti-theft-alerts/{id}` and `POST {api}/anti-theft-alerts/{id}/results`. Blocking. */
class AlertsHttp(private val http: OkHttpClient) {
    fun fetch(api: HttpUrl, deviceId: String): AlertQuery? = null

    fun postResult(api: HttpUrl, deviceId: String, body: ResultBody): PostOutcome = PostOutcome.RETRY
}

/** [AlertsHttp] bound to the current device API address and device id; nothing is sent before enrolment. */
class HttpAlertsApi(
    private val http: AlertsHttp,
    private val api: () -> HttpUrl?,
    private val deviceId: () -> String?,
) : AlertsApi {
    override fun fetch(): AlertQuery? = null

    override fun post(body: ResultBody): PostOutcome = PostOutcome.RETRY
}
