package com.jorge.locator.contacts

import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import okhttp3.HttpUrl
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import java.io.IOException

private val REGION = Regex("^[A-Z]{2}$")
private val JSON = "application/json".toMediaType()

/** `GET {api}/policies/{device}/call` and `POST {api}/contacts/{device}/sync`. Blocking. */
class ContactsHttp(private val http: OkHttpClient) {
    /** The policy's default region; null when not obtained. */
    fun fetchRegion(api: HttpUrl, deviceId: String): String? {
        val url = api.newBuilder().addPathSegment("policies").addPathSegment(deviceId).addPathSegment("call").build()
        return try {
            http.newCall(Request.Builder().url(url).get().build()).execute().use { response ->
                if (response.code == 200) parseRegion(response.body?.string().orEmpty()) else null
            }
        } catch (e: IOException) {
            null
        }
    }

    /** True only when the server answers 200. */
    fun send(api: HttpUrl, deviceId: String, body: String): Boolean {
        val url = api.newBuilder().addPathSegment("contacts").addPathSegment(deviceId).addPathSegment("sync").build()
        return try {
            http.newCall(Request.Builder().url(url).post(body.toRequestBody(JSON)).build()).execute().use { it.code == 200 }
        } catch (e: IOException) {
            false
        }
    }

    private fun parseRegion(text: String): String? = try {
        val region = (Json.parseToJsonElement(text) as? JsonObject)?.get("default_region") as? JsonPrimitive
        region?.takeIf { it.isString }?.content?.takeIf { REGION.matches(it) }
    } catch (e: SerializationException) {
        null
    }
}
