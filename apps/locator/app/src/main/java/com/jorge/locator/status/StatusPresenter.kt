package com.jorge.locator.status

import android.Manifest.permission.ACCESS_BACKGROUND_LOCATION
import android.Manifest.permission.ACCESS_FINE_LOCATION
import android.Manifest.permission.POST_NOTIFICATIONS
import com.jorge.locator.commands.ChannelState
import com.jorge.locator.enrolment.EnrolmentState
import com.jorge.locator.queue.QueueStatus
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale

// Every screen text is fixed Spanish, independent of the device language.
const val VERSION_PREFIX = "Versión "
const val PERMISSIONS_TITLE = "Permisos"
const val CONNECTION_TITLE = "Alta y conexión"
const val PRECISE_LOCATION = "Ubicación precisa"
const val BACKGROUND_LOCATION = "Ubicación en segundo plano"
const val NOTIFICATIONS = "Notificaciones"
const val LAST_FIX = "Último fix"
const val LAST_SEND = "Último envío al server"
const val COMMAND_CONNECTION = "Conexión de comandos"
const val GRANTED = "concedido"
const val NOT_GRANTED = "no concedido"
const val NO_DATA = "sin datos"
const val CHANNEL_CONNECTED = "conectada"
const val CHANNEL_CONNECTING = "conectando"
const val CHANNEL_DISCONNECTED = "desconectada, reconectando"
const val CHANNEL_NOT_ENROLLED = "sin alta"

data class StatusContent(
    val appName: String,
    val versionText: String,
    val sections: List<StatusSection>,
    val antiTheft: AntiTheftSection = presentAntiTheft(AntiTheftView.Consulting, ZoneId.systemDefault()),
)

data class StatusSection(val title: String, val rows: List<StatusRow>)

data class StatusRow(val label: String, val value: String) {
    val text: String get() = "$label: $value"
}

const val QUEUED = "Elementos en cola"

const val ENROLMENT_TITLE = "Alta del device"
const val ENROLMENT = "Alta"
const val DEVICE_ID = "Id del device"
const val DEVICE_API = "Device API"
const val FINGERPRINT = "Huella del certificado"
const val NOT_ENROLLED = "sin alta"
const val AWAITING_CERTIFICATE = "falta el certificado"
const val ENROLLED_UNTIL = "completa, válida hasta "
const val NOT_CONFIGURED = "sin configurar"
const val SENDING = "Envío al server"
const val SENDING_ACTIVE = "activo, con el certificado de cliente"
const val SENDING_STOPPED = "detenido hasta completar el alta"

/** What the enrolment section shows: its state, the device id and the provisioned device API address. */
data class EnrolmentInfo(val state: EnrolmentState, val deviceId: String?, val api: String?)

fun presentStatus(
    app: AppInfo,
    permissions: PermissionState,
    queue: QueueStatus,
    zone: ZoneId,
    enrolment: EnrolmentInfo? = null,
    channel: ChannelState? = null,
): StatusContent {
    fun row(label: String, permission: String) =
        StatusRow(label, if (permissions.isGranted(permission)) GRANTED else NOT_GRANTED)

    return StatusContent(
        appName = app.name,
        versionText = VERSION_PREFIX + app.version,
        sections = listOf(
            StatusSection(
                PERMISSIONS_TITLE,
                listOf(
                    row(PRECISE_LOCATION, ACCESS_FINE_LOCATION),
                    row(BACKGROUND_LOCATION, ACCESS_BACKGROUND_LOCATION),
                    row(NOTIFICATIONS, POST_NOTIFICATIONS),
                ),
            ),
            StatusSection(
                CONNECTION_TITLE,
                listOf(
                    StatusRow(LAST_FIX, NO_DATA),
                    StatusRow(LAST_SEND, queue.lastConfirmedMs()?.let { formatTime(it, zone) } ?: NO_DATA),
                    StatusRow(COMMAND_CONNECTION, channelText(channel)),
                    StatusRow(QUEUED, queue.count().toString()),
                ),
            ),
        ) + listOfNotNull(enrolment?.let { enrolmentSection(it, zone) }),
    )
}

private fun enrolmentSection(info: EnrolmentInfo, zone: ZoneId): StatusSection {
    val state = info.state
    val rows = mutableListOf(
        StatusRow(
            ENROLMENT,
            when (state) {
                EnrolmentState.NotStarted -> NOT_ENROLLED
                EnrolmentState.AwaitingCertificate -> AWAITING_CERTIFICATE
                is EnrolmentState.Complete -> ENROLLED_UNTIL + formatTime(state.notAfterMs, zone)
            },
        ),
        StatusRow(DEVICE_ID, info.deviceId ?: NO_DATA),
        StatusRow(DEVICE_API, info.api ?: NOT_CONFIGURED),
        StatusRow(SENDING, if (state is EnrolmentState.Complete && info.api != null) SENDING_ACTIVE else SENDING_STOPPED),
    )
    if (state is EnrolmentState.Complete) rows += StatusRow(FINGERPRINT, state.fingerprint)
    return StatusSection(ENROLMENT_TITLE, rows)
}

private fun channelText(channel: ChannelState?): String = when (channel) {
    null -> NO_DATA
    ChannelState.CONNECTED -> CHANNEL_CONNECTED
    ChannelState.CONNECTING -> CHANNEL_CONNECTING
    ChannelState.DISCONNECTED -> CHANNEL_DISCONNECTED
    ChannelState.NOT_ENROLLED -> CHANNEL_NOT_ENROLLED
}

private val TIME_FORMAT = DateTimeFormatter.ofPattern("dd/MM/yyyy HH:mm", Locale.ROOT)

private fun formatTime(ms: Long, zone: ZoneId): String = TIME_FORMAT.format(Instant.ofEpochMilli(ms).atZone(zone))
