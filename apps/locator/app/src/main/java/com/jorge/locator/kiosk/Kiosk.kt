package com.jorge.locator.kiosk

import com.jorge.locator.commands.KioskCommandHandler

/** The kiosk commands and the fetching of the schedules. */
class Kiosk(
    private val controller: KioskController,
    private val fetch: suspend () -> List<LockSchedule>?,
) : KioskCommandHandler {
    /** Applies the stored state at once, then replaces the schedules if the server has a different set. */
    suspend fun onServiceStarted() {
        controller.reevaluate()
        fetch()?.let { controller.replaceIfDifferent(it) }
    }

    override suspend fun lock(): Boolean = controller.lock()

    override suspend fun unlock(): Boolean = controller.unlock()

    override suspend fun reloadSchedules(): Boolean {
        val set = fetch() ?: return false
        controller.replaceSchedules(set)
        return true
    }
}
