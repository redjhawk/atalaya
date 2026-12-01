package com.jorge.locator.foreground

data class Channel(val id: String, val name: String, val importance: Importance)

enum class Importance { LOW, DEFAULT, HIGH }

data class ServiceNotification(
    val id: Int,
    val channel: Channel,
    val text: String,
    val actions: List<String> = emptyList(),
    val expandedText: String? = null,
    val showsTime: Boolean = false,
)

enum class ForegroundType { LOCATION, SHORT_SERVICE }

/** What Android does with the service and its notification. */
interface NotificationSurface {
    /** Runs the service in the foreground showing [notification] (same id replaces it). */
    fun startForeground(notification: ServiceNotification, type: ForegroundType)

    /** Shows or updates [notification] while the service runs. */
    fun show(notification: ServiceNotification)

    /** Removes the notification and stops the service. */
    fun stop()
}
