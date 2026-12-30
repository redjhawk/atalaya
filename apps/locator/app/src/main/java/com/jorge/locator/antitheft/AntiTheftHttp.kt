package com.jorge.locator.antitheft

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import okhttp3.HttpUrl
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import java.io.IOException
import java.util.concurrent.TimeUnit

@Serializable
private class AntiTheftStatus(val active: Boolean, @SerialName("ends_at") val endsAt: Long?)

private val AntiTheftJson = Json { ignoreUnknownKeys = true }

/** `GET {api}/anti-theft-status/{device}` and `POST …/activate`. Blocking; every failure is [AntiTheftReply.Failed]. */
class AntiTheftHttp(private val http: OkHttpClient, private val timeoutMs: Long = 15_000) {
    fun status(api: HttpUrl, deviceId: String): AntiTheftReply =
        call(Request.Builder().url(statusUrl(api, deviceId).build()).get().build(), setOf(200))

    /** The state for high-frequency tracking; null on any failure. */
    fun fetch(api: HttpUrl, deviceId: String): AntiTheftState? {
        val url = statusUrl(api, deviceId).build()
        return try {
            http.newCall(Request.Builder().url(url).get().build()).execute().use { response ->
                if (response.code == 200) parseAntiTheftState(response.body?.string().orEmpty()) else null
            }
        } catch (e: IOException) {
            null
        }
    }

    fun activate(api: HttpUrl, deviceId: String): AntiTheftReply {
        val url = statusUrl(api, deviceId).addPathSegment("activate").build()
        return call(Request.Builder().url(url).post(ByteArray(0).toRequestBody()).build(), setOf(200, 201))
    }

    private fun statusUrl(api: HttpUrl, deviceId: String): HttpUrl.Builder =
        api.newBuilder().addPathSegment("anti-theft-status").addPathSegment(deviceId)

    private fun call(request: Request, accepted: Set<Int>): AntiTheftReply = try {
        val client = http.newBuilder().callTimeout(timeoutMs, TimeUnit.MILLISECONDS).build()
        client.newCall(request).execute().use { response ->
            if (response.code in accepted) parse(response.body?.string().orEmpty()) else AntiTheftReply.Failed
        }
    } catch (e: IOException) {
        AntiTheftReply.Failed
    }

    private fun parse(body: String): AntiTheftReply {
        val status = try {
            AntiTheftJson.decodeFromString(AntiTheftStatus.serializer(), body)
        } catch (e: IllegalArgumentException) {
            return AntiTheftReply.Failed
        }
        val endsAt = status.endsAt
        return when {
            status.active && endsAt != null -> AntiTheftReply.Active(endsAt)
            !status.active && endsAt == null -> AntiTheftReply.Inactive
            else -> AntiTheftReply.Failed
        }
    }
}
