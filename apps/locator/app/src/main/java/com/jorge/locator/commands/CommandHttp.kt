package com.jorge.locator.commands

import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import okhttp3.HttpUrl
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import java.io.IOException

@Serializable
data class WireCommandList(val commands: List<WireCommand>)

/**
 * The HTTP side of the commands. [pending] takes the commands left pending while the connection was down
 * (`GET {api}/commands/{device id}`, #32). [send] sends the acks that could not go over the command connection with `POST {api}/commands/{device id}/ack`. An ack the
 * server did not take is kept and sent again when the connection opens; the server answers a repeated ack without
 * change, so sending one twice is harmless. Kept in memory only: if the process dies the command stays `sent`.
 */
class CommandHttp(private val http: OkHttpClient) {
    private val unsent = LinkedHashMap<Long, WireAck>()

    /** Sends [ack] now; blocking. */
    fun send(api: HttpUrl, deviceId: String, ack: WireAck) {
        if (!post(api, deviceId, ack)) synchronized(unsent) { unsent[ack.id] = ack }
    }

    /** Sends every kept ack again; blocking. */
    fun flush(api: HttpUrl, deviceId: String) {
        val pending = synchronized(unsent) { unsent.values.toList() }
        for (ack in pending) {
            if (post(api, deviceId, ack)) synchronized(unsent) { unsent.remove(ack.id) }
        }
    }

    /** The device's pending commands, now `sent`; null when the server could not be asked. Blocking. */
    fun pending(api: HttpUrl, deviceId: String): List<WireCommand>? {
        val url = api.newBuilder().addPathSegment("commands").addPathSegment(deviceId).build()
        return try {
            http.newCall(Request.Builder().url(url).get().build()).execute().use { response ->
                if (response.code != 200) return null
                CommandJson.decodeFromString<WireCommandList>(response.body?.string().orEmpty()).commands
            }
        } catch (e: IOException) {
            null
        } catch (e: IllegalArgumentException) {
            null
        }
    }

    fun unsentCount(): Int = synchronized(unsent) { unsent.size }

    /** `true` when the server took it, or will never take it (unknown command or status conflict). */
    private fun post(api: HttpUrl, deviceId: String, ack: WireAck): Boolean {
        val url = api.newBuilder().addPathSegment("commands").addPathSegment(deviceId).addPathSegment("ack").build()
        val request = Request.Builder().url(url).post(CommandJson.encodeToString(ack).toRequestBody(JSON)).build()
        return try {
            http.newCall(request).execute().use { it.code == 200 || it.code == 404 || it.code == 409 }
        } catch (e: IOException) {
            false
        }
    }

    private companion object {
        val JSON = "application/json".toMediaType()
    }
}
