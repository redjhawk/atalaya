package com.jorge.locator.alerts

import com.jorge.locator.queue.writeAtomically
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import java.io.File

/** The stored activation: its id, its end, and whether the device already alerted its end. */
data class StoredActivation(val id: Long, val endsAt: Long, val closedLocally: Boolean)

/** What the last successful query left on the device. */
data class AlertState(
    val deviceName: String? = null,
    val activation: StoredActivation? = null,
    val numbers: List<AlertNumber> = emptyList(),
)

/** Everything the store keeps: the state, the events already alerted (oldest first) and the unsent results. */
internal data class AlertData(
    val state: AlertState = AlertState(),
    val alerted: List<AlertEvent> = emptyList(),
    val unsent: List<ResultBody> = emptyList(),
)

/** `anti-theft-alerts.json` in [dir] (TS-ANTIALERT-016). An unreadable file is an empty store. */
class AlertStore(private val dir: File) {
    private val file = File(dir, "anti-theft-alerts.json")

    fun load(): AlertState = read().state

    internal fun read(): AlertData {
        val stored = try {
            format.decodeFromString(StoreFile.serializer(), file.readText())
        } catch (e: Exception) {
            return AlertData()
        }
        return AlertData(
            state = AlertState(
                deviceName = stored.deviceName,
                activation = stored.activation?.let { StoredActivation(it.id, it.endsAt, it.closedLocally) },
                numbers = stored.numbers.map { AlertNumber(it.name, it.number) },
            ),
            alerted = stored.alerted.map { AlertEvent(it.activationId, it.type, it.at) },
            unsent = stored.unsent,
        )
    }

    internal fun write(data: AlertData) {
        val state = data.state
        val stored = StoreFile(
            deviceName = state.deviceName,
            activation = state.activation?.let { ActivationFile(it.id, it.endsAt, it.closedLocally) },
            numbers = state.numbers.map { NumberFile(it.name, it.number) },
            alerted = data.alerted.takeLast(MAX_ALERTED).map { EventFile(it.activationId, it.type, it.at) },
            unsent = data.unsent,
        )
        dir.mkdirs()
        writeAtomically(file, format.encodeToString(StoreFile.serializer(), stored))
    }

    private companion object {
        const val MAX_ALERTED = 200
        val format = Json { ignoreUnknownKeys = true }
    }
}

@Serializable
private class ActivationFile(
    val id: Long,
    @SerialName("ends_at") val endsAt: Long,
    @SerialName("closed_locally") val closedLocally: Boolean,
)

@Serializable
private class NumberFile(val name: String, val number: String)

@Serializable
private class EventFile(@SerialName("activation_id") val activationId: Long, val type: String, val at: Long)

@Serializable
private class StoreFile(
    @SerialName("device_name") val deviceName: String?,
    val activation: ActivationFile?,
    val numbers: List<NumberFile>,
    val alerted: List<EventFile>,
    val unsent: List<ResultBody>,
)
