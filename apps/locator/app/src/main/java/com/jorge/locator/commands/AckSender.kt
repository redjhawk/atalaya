package com.jorge.locator.commands

import kotlinx.serialization.encodeToString
import okhttp3.HttpUrl
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import java.io.IOException

/**
 * Sends the acks that could not go over the command connection with `POST {api}/commands/{device id}/ack`. An ack the
 * server did not take is kept and sent again when the connection opens; the server answers a repeated ack without
 * change, so sending one twice is harmless. Kept in memory only: if the process dies the command stays `sent`.
 */
class AckSender(private val http: OkHttpClient) {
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
