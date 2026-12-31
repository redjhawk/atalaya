package com.jorge.locator.alarm

import com.jorge.locator.queue.Connectivity
import okhttp3.HttpUrl
import okhttp3.OkHttpClient
import java.io.File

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
    // Stub: the developer implements the reports.
    fun stopped(alarmId: Long, reason: StopReason): ReportOutcome = ReportOutcome.Kept

    fun pinFailed(alarmId: Long, atMs: Long): ReportOutcome = ReportOutcome.Kept

    /** Sends every kept report again, in the order produced: the command connection opened or enrolment completed. */
    fun flush() = Unit

    fun keptCount(): Int = 0
}
