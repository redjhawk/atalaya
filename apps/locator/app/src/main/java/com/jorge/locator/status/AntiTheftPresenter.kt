package com.jorge.locator.status

import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale

const val ANTI_THEFT_TITLE = "Modo antirrobo"
const val ANTI_THEFT_CONSULTING = "Modo antirrobo: consultando…"
const val ANTI_THEFT_ACTIVE_UNTIL = "Modo antirrobo: activo hasta "
const val ANTI_THEFT_INACTIVE = "Modo antirrobo: inactivo"
const val ANTI_THEFT_QUERY_FAILED = "Modo antirrobo: no se pudo consultar"
const val ANTI_THEFT_ACTIVATING = "Modo antirrobo: activando…"
const val ANTI_THEFT_ACTIVATION_FAILED = "No se pudo activar el modo antirrobo"
const val ANTI_THEFT_ACTIVATE = "Activar modo antirrobo"
const val ANTI_THEFT_RETRY = "Reintentar"

sealed interface AntiTheftView {
    data object Consulting : AntiTheftView

    data class Active(val endsAtMs: Long) : AntiTheftView

    data class Inactive(val failed: Boolean = false) : AntiTheftView

    data object QueryFailed : AntiTheftView

    data object Activating : AntiTheftView
}

enum class AntiTheftButton(val label: String) { ACTIVATE(ANTI_THEFT_ACTIVATE), RETRY(ANTI_THEFT_RETRY) }

data class AntiTheftSection(val title: String, val line: String, val notice: String?, val button: AntiTheftButton?)

private val END_FORMAT = DateTimeFormatter.ofPattern("HH:mm", Locale.ROOT)

fun presentAntiTheft(view: AntiTheftView, zone: ZoneId): AntiTheftSection {
    fun section(line: String, notice: String? = null, button: AntiTheftButton? = null) =
        AntiTheftSection(ANTI_THEFT_TITLE, line, notice, button)

    return when (view) {
        AntiTheftView.Consulting -> section(ANTI_THEFT_CONSULTING)
        is AntiTheftView.Active ->
            section(ANTI_THEFT_ACTIVE_UNTIL + END_FORMAT.format(Instant.ofEpochMilli(view.endsAtMs).atZone(zone)))
        is AntiTheftView.Inactive -> section(
            ANTI_THEFT_INACTIVE,
            if (view.failed) ANTI_THEFT_ACTIVATION_FAILED else null,
            AntiTheftButton.ACTIVATE,
        )
        AntiTheftView.QueryFailed -> section(ANTI_THEFT_QUERY_FAILED, button = AntiTheftButton.RETRY)
        AntiTheftView.Activating -> section(ANTI_THEFT_ACTIVATING)
    }
}
