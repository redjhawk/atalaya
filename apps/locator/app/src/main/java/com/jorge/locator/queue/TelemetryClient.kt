package com.jorge.locator.queue

import okhttp3.HttpUrl
import okhttp3.OkHttpClient

sealed interface SendResult {
    data class Confirmed(val confirmation: Confirmation) : SendResult

    /** 400. */
    data object Rejected : SendResult

    /** No response, another status, or an unparseable 200. */
    data object Failed : SendResult
}

class TelemetryClient(private val http: OkHttpClient) {
    fun send(api: HttpUrl, deviceId: String, batch: Batch): SendResult = SendResult.Failed

    companion object {
        fun defaultHttp(): OkHttpClient = OkHttpClient()
    }
}
