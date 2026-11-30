package com.jorge.locator.status

/** Holds the status snapshot; permissions are re-read only when the screen is shown or returns to foreground. */
class StatusScreen(private val app: AppInfo, private val permissions: PermissionState) {
    var content: StatusContent? = null
        private set

    fun shown() = refresh()

    fun returnedToForeground() = refresh()

    private fun refresh() {
        content = presentStatus(app, permissions)
    }
}
