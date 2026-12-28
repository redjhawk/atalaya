package com.jorge.locator.status

import java.time.ZoneId

sealed interface AntiTheftView {
    data object Consulting : AntiTheftView

    data class Active(val endsAtMs: Long) : AntiTheftView

    data class Inactive(val failed: Boolean = false) : AntiTheftView

    data object QueryFailed : AntiTheftView

    data object Activating : AntiTheftView
}

enum class AntiTheftButton(val label: String) { ACTIVATE(""), RETRY("") }

data class AntiTheftSection(val title: String, val line: String, val notice: String?, val button: AntiTheftButton?)

/** Not implemented yet. */
fun presentAntiTheft(view: AntiTheftView, zone: ZoneId): AntiTheftSection = AntiTheftSection("", "", null, null)
