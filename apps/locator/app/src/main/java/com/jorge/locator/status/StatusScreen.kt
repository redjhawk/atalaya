package com.jorge.locator.status

class StatusScreen(private val app: AppInfo, private val permissions: PermissionState) {
    var content: StatusContent? = null
        private set

    // Stub: implemented in the development stage of #25.
    fun shown() {}

    fun returnedToForeground() {}
}
