package com.jorge.locator.alerts

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json
import okhttp3.HttpUrl
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import java.io.IOException

/** `GET {api}/anti-theft-alerts/{id}` and `POST {api}/anti-theft-alerts/{id}/results`. Blocking. */
class AlertsHttp(private val http: OkHttpClient) {
    fun fetch(api: HttpUrl, deviceId: String): AlertQuery? {
        val url = api.newBuilder().addPathSegment("anti-theft-alerts").addPathSegment(deviceId).build()
        return try {
            http.newCall(Request.Builder().url(url).get().build()).execute().use { response ->
                if (response.code == 200) parseQuery(response.body?.string().orEmpty()) else null
            }
        } catch (e: IOException) {
            null
        }
    }

    fun postResult(api: HttpUrl, deviceId: String, body: ResultBody): PostOutcome {
        val url = api.newBuilder().addPathSegment("anti-theft-alerts").addPathSegment(deviceId)
            .addPathSegment("results").build()
        val payload = wire.encodeToString(ResultBody.serializer(), body).toRequestBody(JSON_TYPE)
        return try {
            http.newCall(Request.Builder().url(url).post(payload).build()).execute().use { response ->
                when (response.code) {
                    200 -> PostOutcome.STORED
                    404 -> PostOutcome.NOT_REGISTERED
                    400 -> PostOutcome.REJECTED
                    else -> PostOutcome.RETRY
                }
            }
        } catch (e: IOException) {
            PostOutcome.RETRY
        }
    }

    private companion object {
        val JSON_TYPE = "application/json".toMediaType()
        val wire = Json { ignoreUnknownKeys = true }
    }
}

/** [AlertsHttp] bound to the current device API address and device id; nothing is sent before enrolment. */
class HttpAlertsApi(
    private val http: AlertsHttp,
    private val api: () -> HttpUrl?,
    private val deviceId: () -> String?,
) : AlertsApi {
    override fun fetch(): AlertQuery? {
        val url = api() ?: return null
        val id = deviceId() ?: return null
        return http.fetch(url, id)
    }

    override fun post(body: ResultBody): PostOutcome {
        val url = api() ?: return PostOutcome.RETRY
        val id = deviceId() ?: return PostOutcome.RETRY
        return http.postResult(url, id, body)
    }
}

@Serializable
private class NumberWire(val name: String, val number: String)

@Serializable
private class EventWire(@SerialName("activation_id") val activationId: Long, val type: String, val at: Long)

@Serializable
private class QueryWire(
    @SerialName("device_name") val deviceName: String,
    @SerialName("activation_id") val activationId: Long?,
    val active: Boolean,
    @SerialName("ends_at") val endsAt: Long?,
    val numbers: List<NumberWire>,
    val pending: List<EventWire>,
)

private val queryJson = Json { ignoreUnknownKeys = true }

/** A route 1 body; null when it is not of that shape. */
internal fun parseQuery(text: String): AlertQuery? {
    val wire = try {
        queryJson.decodeFromString(QueryWire.serializer(), text)
    } catch (e: SerializationException) {
        return null
    } catch (e: IllegalArgumentException) {
        return null
    }
    return AlertQuery(
        deviceName = wire.deviceName,
        activationId = wire.activationId,
        active = wire.active,
        endsAt = wire.endsAt,
        numbers = wire.numbers.map { AlertNumber(it.name, it.number) },
        pending = wire.pending.map { AlertEvent(it.activationId, it.type, it.at) },
    )
}
