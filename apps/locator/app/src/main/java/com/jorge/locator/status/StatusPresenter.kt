package com.jorge.locator.status

data class StatusContent(val appName: String, val versionText: String, val sections: List<StatusSection>)

data class StatusSection(val title: String, val rows: List<StatusRow>)

data class StatusRow(val label: String, val value: String) {
    val text: String get() = "$label: $value"
}

// Stub: implemented in the development stage of #25.
fun presentStatus(app: AppInfo, permissions: PermissionState): StatusContent = StatusContent("", "", emptyList())
