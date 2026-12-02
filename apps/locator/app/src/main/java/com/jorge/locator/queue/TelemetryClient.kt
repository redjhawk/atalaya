package com.jorge.locator.queue

import kotlinx.serialization.SerializationException
import kotlinx.serialization.encodeToString
import okhttp3.HttpUrl
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody
import okhttp3.RequestBody.Companion.toRequestBody
import okio.BufferedSink
import java.io.IOException
import java.util.concurrent.TimeUnit

sealed interface SendResult {
    data class Confirmed(val confirmation: Confirmation) : SendResult

    /** 400. */
    data object Rejected : SendResult

    /** No response, another status, or an unparseable 200. */
    data object Failed : SendResult
}

class TelemetryClient(private val http: OkHttpClient) {
    /** Sends [batch] to `POST {api}/telemetry/{deviceId}`; blocking. */
    fun send(api: HttpUrl, deviceId: String, batch: Batch): SendResult {
        val url = api.newBuilder().addPathSegment("telemetry").addPathSegment(deviceId).build()
        val request = Request.Builder()
            .url(url)
            .post(OneShotBody(WireJson.encodeToString(batch).toRequestBody(JSON)))
            .build()
        return try {
            http.newCall(request).execute().use { response ->
                when (response.code) {
                    200 -> parse(response.body?.string().orEmpty())
                    400 -> SendResult.Rejected
                    else -> SendResult.Failed
                }
            }
        } catch (e: IOException) {
            SendResult.Failed
        }
    }

    private fun parse(body: String): SendResult = try {
        SendResult.Confirmed(WireJson.decodeFromString<Confirmation>(body))
    } catch (e: SerializationException) {
        SendResult.Failed
    } catch (e: IllegalArgumentException) {
        SendResult.Failed
    }

    /**
     * OkHttp may still try another address when connecting fails, but never resends a one-shot body once the request
     * started, so a cut connection is never silently resent within the same call.
     */
    private class OneShotBody(private val body: RequestBody) : RequestBody() {
        override fun contentType() = body.contentType()

        override fun contentLength() = body.contentLength()

        override fun writeTo(sink: BufferedSink) = body.writeTo(sink)

        override fun isOneShot() = true
    }

    companion object {
        private val JSON = "application/json".toMediaType()

        fun defaultHttp(): OkHttpClient = OkHttpClient.Builder()
            .connectTimeout(15, TimeUnit.SECONDS)
            .readTimeout(30, TimeUnit.SECONDS)
            .writeTimeout(30, TimeUnit.SECONDS)
            .callTimeout(60, TimeUnit.SECONDS)
            .build()
    }
}
