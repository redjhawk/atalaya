package com.jorge.locator.status

import com.jorge.locator.commands.ChannelState
import com.jorge.locator.queue.QueueStatus
import java.time.ZoneId

/** Holds the status snapshot; values are re-read only when the screen is shown or returns to foreground. */
class StatusScreen(
    private val app: AppInfo,
    private val permissions: PermissionState,
    private val queue: QueueStatus,
    private val enrolment: () -> EnrolmentInfo? = { null },
    private val channel: () -> ChannelState? = { null },
    private val antiTheft: () -> AntiTheftView = { AntiTheftView.Consulting },
    private val zone: () -> ZoneId = { ZoneId.systemDefault() },
) {
    var content: StatusContent? = null
        private set

    fun shown() = refresh()

    fun returnedToForeground() = refresh()

    private fun refresh() {
        val zone = zone()
        content = presentStatus(app, permissions, queue, zone, enrolment(), channel())
            .copy(antiTheft = presentAntiTheft(antiTheft(), zone))
    }
}
