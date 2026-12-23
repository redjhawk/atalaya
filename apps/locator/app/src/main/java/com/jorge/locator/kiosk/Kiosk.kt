package com.jorge.locator.kiosk

import com.jorge.locator.commands.KioskCommandHandler

/** The kiosk commands and the fetching of the schedules. */
class Kiosk(
    private val controller: KioskController,
    private val fetch: suspend () -> List<LockSchedule>?,
) : KioskCommandHandler {
    suspend fun onServiceStarted() {
    }

    override suspend fun lock(): Boolean = false

    override suspend fun unlock(): Boolean = false

    override suspend fun reloadSchedules(): Boolean = false
}
