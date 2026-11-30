package com.jorge.locator.status

import android.Manifest.permission.ACCESS_BACKGROUND_LOCATION
import android.Manifest.permission.ACCESS_COARSE_LOCATION
import android.Manifest.permission.ACCESS_FINE_LOCATION
import android.Manifest.permission.POST_NOTIFICATIONS
import com.jorge.locator.FakePermissionState
import org.junit.Assert.assertEquals
import org.junit.Test

class StatusScreenTest {
    private val app = AppInfo("Atalaya Locator", "0.1.0")

    private fun permissionRow(screen: StatusScreen, label: String): String? =
        screen.content?.sections?.flatMap { it.rows }?.firstOrNull { it.label == label }?.text

    private fun permissionRows(screen: StatusScreen): List<String>? =
        screen.content?.sections?.firstOrNull { it.title == "Permisos" }?.rows?.map { it.text }

    @Test
    fun `TC-009 grant while away shows on return to foreground`() {
        val permissions = FakePermissionState(ACCESS_FINE_LOCATION, POST_NOTIFICATIONS)
        val screen = StatusScreen(app, permissions)
        screen.shown()
        permissions.granted += ACCESS_BACKGROUND_LOCATION

        screen.returnedToForeground()

        assertEquals("Ubicación en segundo plano: concedido", permissionRow(screen, "Ubicación en segundo plano"))
    }

    @Test
    fun `TC-010 revocation while away shows on return to foreground`() {
        val permissions = FakePermissionState(POST_NOTIFICATIONS)
        val screen = StatusScreen(app, permissions)
        screen.shown()
        permissions.granted -= POST_NOTIFICATIONS

        screen.returnedToForeground()

        assertEquals("Notificaciones: no concedido", permissionRow(screen, "Notificaciones"))
    }

    @Test
    fun `TC-011 no update while in foreground`() {
        val permissions = FakePermissionState()
        val screen = StatusScreen(app, permissions)
        screen.shown()

        permissions.granted += ACCESS_BACKGROUND_LOCATION

        assertEquals("Ubicación en segundo plano: no concedido", permissionRow(screen, "Ubicación en segundo plano"))
    }

    @Test
    fun `TC-012 repeated return to foreground is idempotent`() {
        val permissions = FakePermissionState(ACCESS_FINE_LOCATION, ACCESS_COARSE_LOCATION, POST_NOTIFICATIONS)
        val screen = StatusScreen(app, permissions)
        screen.shown()
        val expected = listOf(
            "Ubicación precisa: concedido",
            "Ubicación en segundo plano: no concedido",
            "Notificaciones: concedido",
        )

        val seen = (1..3).map {
            screen.returnedToForeground()
            permissionRows(screen)
        }

        assertEquals(listOf(expected, expected, expected), seen)
    }
}
