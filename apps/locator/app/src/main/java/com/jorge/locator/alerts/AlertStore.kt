package com.jorge.locator.alerts

import java.io.File

/** The stored activation: its id, its end, and whether the device already alerted its end. */
data class StoredActivation(val id: Long, val endsAt: Long, val closedLocally: Boolean)

/** What the last successful query left on the device. */
data class AlertState(
    val deviceName: String? = null,
    val activation: StoredActivation? = null,
    val numbers: List<AlertNumber> = emptyList(),
)

/** `anti-theft-alerts.json` in [dir] (TS-ANTIALERT-016). An unreadable file is an empty store. */
class AlertStore(private val dir: File) {
    fun load(): AlertState = AlertState()
}
