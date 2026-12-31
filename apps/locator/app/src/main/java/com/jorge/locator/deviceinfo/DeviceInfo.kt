package com.jorge.locator.deviceinfo

import com.jorge.locator.commands.DeviceInfoCommandHandler
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import okhttp3.HttpUrl
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import java.io.IOException
import java.util.concurrent.TimeUnit

/**
 * The phone's state as Android gives it. Each datum is `null` when it is not available (permission missing, no SIM,
 * airplane mode); a read may also throw.
 */
interface DeviceInfoSource {
    fun batteryLevel(): Int?

    fun charging(): Boolean?

    /** `wifi` or `mobile`. */
    fun networkType(): String?

    /** `2G` to `5G`, for a mobile network. */
    fun generation(): String?

    fun operator(): String?

    fun simInserted(): Boolean?

    fun iccid(): String?

    fun number(): String?

    fun imei(): String?
}

private val NETWORK_TYPES = setOf("wifi", "mobile")
private val GENERATIONS = setOf("2G", "3G", "4G", "5G")
private const val OPERATOR_MAX = 64
private const val ID_MAX = 32

/** A datum that throws counts as unavailable. */
private fun <T> safely(read: () -> T?): T? = try {
    read()
} catch (e: Exception) {
    null
}

private fun text(value: String?, max: Int): String? = value?.takeIf { it.codePointCount(0, it.length) in 1..max }

/** Puts the non-null [fields] in an object; `null` when none is left (absent equals `null` in the contract). */
private fun objectOf(vararg fields: Pair<String, Any?>): JsonObject? {
    val present = fields.mapNotNull { (key, value) ->
        when (value) {
            is Int -> key to JsonPrimitive(value)
            is Boolean -> key to JsonPrimitive(value)
            is String -> key to JsonPrimitive(value)
            else -> null
        }
    }
    return if (present.isEmpty()) null else JsonObject(present.toMap())
}

/** The body of `POST /device-info/{device}/replies` for [requestId], valid under the contract. */
fun deviceInfoReply(requestId: Long, source: DeviceInfoSource): String {
    val level = safely(source::batteryLevel)?.takeIf { it in 0..100 }
    val type = safely(source::networkType)?.takeIf { it in NETWORK_TYPES }
    val generation = if (type == "mobile") safely(source::generation)?.takeIf { it in GENERATIONS } else null
    val inserted = safely(source::simInserted)
    val simId = { read: () -> String? -> if (inserted == false) null else text(safely(read), ID_MAX) }
    val parts = mapOf(
        "battery" to objectOf("level" to level, "charging" to safely(source::charging)),
        "network" to objectOf("type" to type, "generation" to generation),
        "operator" to text(safely(source::operator), OPERATOR_MAX)?.let(::JsonPrimitive),
        "sim" to objectOf("inserted" to inserted, "iccid" to simId(source::iccid), "number" to simId(source::number)),
        "imei" to text(safely(source::imei), ID_MAX)?.let(::JsonPrimitive),
    )
    return buildJsonObject {
        put("request_id", requestId)
        parts.forEach { (key, value) -> if (value != null) put(key, value) }
    }.toString()
}

/** `POST {api}/device-info/{device}/replies`. Blocking; returns the status code, or `null` when there was no answer. */
class DeviceInfoHttp(http: OkHttpClient, timeoutMs: Long = 15_000) {
    private val http = http.newBuilder().callTimeout(timeoutMs, TimeUnit.MILLISECONDS).build()

    fun post(api: HttpUrl, deviceId: String, body: String): Int? {
        val url = api.newBuilder().addPathSegment("device-info").addPathSegment(deviceId).addPathSegment("replies")
            .build()
        val request = Request.Builder().url(url).post(body.toRequestBody(JSON)).build()
        return try {
            http.newCall(request).execute().use { it.code }
        } catch (e: IOException) {
            null
        }
    }

    private companion object {
        val JSON = "application/json".toMediaType()
    }
}

/** Runs `REQUEST_DEVICE_INFO`: reads the source and posts the reply; `true` when the server took it (`200`/`201`). */
class DeviceInfo(
    private val source: DeviceInfoSource,
    private val client: DeviceInfoHttp,
    private val api: () -> HttpUrl?,
    private val deviceId: () -> String?,
) : DeviceInfoCommandHandler {
    override suspend fun reply(requestId: Long): Boolean = withContext(Dispatchers.IO) {
        val base = api()
        val id = deviceId()
        if (base == null || id == null) return@withContext false
        val code = client.post(base, id, deviceInfoReply(requestId, source))
        code == 200 || code == 201
    }
}
