package com.jorge.locator.alarm

import com.jorge.locator.queue.Connectivity
import com.jorge.locator.queue.writeAtomically
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import kotlinx.serialization.json.put
import okhttp3.HttpUrl
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import java.io.File
import java.io.IOException
import kotlin.concurrent.thread

/** What the siren answers to a stop order. */
enum class StopOutcome {
    /** It was ringing and is now silent. */
    STOPPED,

    /** Nothing was ringing: the wanted state already holds. */
    NOT_RINGING,

    /** It could not be stopped. */
    FAILED,
}

/** The siren as the command connection drives it (`SOUND_ALARM`, `STOP_ALARM`); the next use cases of #142 build it. */
interface AlarmCommandHandler {
    /** `true` when alarm [alarmId] is sounding. */
    suspend fun sound(alarmId: Long): Boolean

    suspend fun stop(alarmId: Long): StopOutcome
}

/** Why the device ended an alarm by itself; a panel stop is told only by the ack of `STOP_ALARM`. */
enum class StopReason { TIMEOUT, PIN, MODE_ENDED }

/** What became of a report. */
sealed interface ReportOutcome {
    /** The server took it: alarm [alarmId] is now [status]. */
    data class Taken(val alarmId: Long, val status: String) : ReportOutcome

    /** The server will never take it (`400`, `404`, `409`): dropped. */
    data object Dropped : ReportOutcome

    /** Not taken yet: kept and sent again later. */
    data object Kept : ReportOutcome
}

/**
 * The alarm reports, `POST {api}/anti-theft-alarm/{device id}/reports` over the mutual TLS client (ADR 0003). A report
 * not taken is kept in [dir] and sent again by [flush] or when the network comes back. Blocking.
 */
class AlarmReports(
    private val http: OkHttpClient,
    private val api: () -> HttpUrl?,
    private val deviceId: () -> String?,
    private val connectivity: Connectivity,
    private val dir: File,
) {
    private val file = File(dir, FILE)
    private val kept: MutableList<String> = read()

    init {
        connectivity.onAvailable { thread(name = "alarm-reports") { flush() } }
    }

    fun stopped(alarmId: Long, reason: StopReason): ReportOutcome =
        report(
            buildJsonObject {
                put("type", "STOPPED")
                put("alarm_id", alarmId)
                put("reason", reason.name.lowercase())
            },
        )

    fun pinFailed(alarmId: Long, atMs: Long): ReportOutcome =
        report(
            buildJsonObject {
                put("type", "PIN_FAILED")
                put("alarm_id", alarmId)
                put("at", atMs)
            },
        )

    /** Sends every kept report again, in the order produced: the command connection opened or enrolment completed. */
    @Synchronized
    fun flush() {
        sendKept()
    }

    @Synchronized
    fun keptCount(): Int = kept.size

    /** Keeps [body] behind the reports already kept and sends them all in order; the outcome of [body]. */
    @Synchronized
    private fun report(body: JsonObject): ReportOutcome {
        val text = body.toString()
        kept += text
        save()
        // [body] is the last one kept: its outcome is the last one sent, if every one was.
        return sendKept()
    }

    /** Sends the kept reports in order, stopping at the first one not taken; the outcome of the last one tried. */
    private fun sendKept(): ReportOutcome {
        var outcome: ReportOutcome = ReportOutcome.Kept
        while (kept.isNotEmpty()) {
            outcome = post(kept.first())
            if (outcome == ReportOutcome.Kept) break
            kept.removeAt(0)
            save()
        }
        return outcome
    }

    private fun post(body: String): ReportOutcome {
        val base = api() ?: return ReportOutcome.Kept
        val id = deviceId() ?: return ReportOutcome.Kept
        if (!connectivity.isAvailable()) return ReportOutcome.Kept
        val url = base.newBuilder().addPathSegment("anti-theft-alarm").addPathSegment(id).addPathSegment("reports")
            .build()
        val request = Request.Builder().url(url).post(body.toRequestBody(JSON)).build()
        return try {
            http.newCall(request).execute().use { response ->
                when (response.code) {
                    200 -> taken(response.body?.string().orEmpty())
                    400, 404, 409 -> ReportOutcome.Dropped
                    else -> ReportOutcome.Kept
                }
            }
        } catch (e: IOException) {
            ReportOutcome.Kept
        }
    }

    private fun taken(body: String): ReportOutcome = try {
        val answer = Json.parseToJsonElement(body).jsonObject
        ReportOutcome.Taken(
            answer.getValue("alarm_id").jsonPrimitive.long,
            answer.getValue("status").jsonPrimitive.content,
        )
    } catch (e: IllegalArgumentException) {
        ReportOutcome.Kept
    } catch (e: NoSuchElementException) {
        ReportOutcome.Kept
    }

    private fun read(): MutableList<String> = try {
        if (file.exists()) file.readLines().filter { it.isNotBlank() }.toMutableList() else mutableListOf()
    } catch (e: IOException) {
        mutableListOf()
    }

    private fun save() {
        try {
            file.parentFile?.mkdirs()
            writeAtomically(file, kept.joinToString("") { "$it\n" })
        } catch (e: IOException) {
            // Still kept while the process lives.
        }
    }

    private companion object {
        const val FILE = "alarm-reports"
        val JSON = "application/json".toMediaType()
    }
}
