package com.jorge.locator.status

import android.Manifest.permission.ACCESS_BACKGROUND_LOCATION
import android.Manifest.permission.ACCESS_FINE_LOCATION
import android.Manifest.permission.POST_NOTIFICATIONS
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

data class StatusContent(val appName: String, val versionText: String, val sections: List<StatusSection>)

data class StatusSection(val title: String, val rows: List<StatusRow>)

data class StatusRow(val label: String, val value: String) {
    val text: String get() = "$label: $value"
}

const val QUEUED = "Elementos en cola"

fun presentStatus(app: AppInfo, permissions: PermissionState, queue: QueueStatus, zone: ZoneId): StatusContent {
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
                    StatusRow(COMMAND_CONNECTION, NO_DATA),
                    StatusRow(QUEUED, queue.count().toString()),
                ),
            ),
        ),
    )
}

private val TIME_FORMAT = DateTimeFormatter.ofPattern("dd/MM/yyyy HH:mm", Locale.ROOT)

private fun formatTime(ms: Long, zone: ZoneId): String = TIME_FORMAT.format(Instant.ofEpochMilli(ms).atZone(zone))
