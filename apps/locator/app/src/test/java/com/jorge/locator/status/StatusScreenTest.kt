package com.jorge.locator.status

import android.Manifest.permission.ACCESS_BACKGROUND_LOCATION
import android.Manifest.permission.ACCESS_COARSE_LOCATION
import android.Manifest.permission.ACCESS_FINE_LOCATION
import android.Manifest.permission.POST_NOTIFICATIONS
import com.jorge.locator.FakePermissionState
import com.jorge.locator.FakeQueueStatus
import com.jorge.locator.location.T0
import com.jorge.locator.queue.QueueTestBase
import com.jorge.locator.queue.R1
import org.junit.Assert.assertEquals
import org.junit.Test
import java.time.ZoneId

class StatusScreenTest : QueueTestBase() {
    private val app = AppInfo("Atalaya Locator", "0.1.0")
    private val emptyQueue = FakeQueueStatus(null, 0)

    private fun permissionRow(screen: StatusScreen, label: String): String? =
        screen.content?.sections?.flatMap { it.rows }?.firstOrNull { it.label == label }?.text

    private fun permissionRows(screen: StatusScreen): List<String>? =
        screen.content?.sections?.firstOrNull { it.title == "Permisos" }?.rows?.map { it.text }

    private fun queueRows(screen: StatusScreen): List<String?> =
        listOf(permissionRow(screen, "Último envío al server"), permissionRow(screen, "Elementos en cola"))

    @Test
    fun `TC-009 grant while away shows on return to foreground`() {
        val permissions = FakePermissionState(ACCESS_FINE_LOCATION, POST_NOTIFICATIONS)
        val screen = StatusScreen(app, permissions, emptyQueue)
        screen.shown()
        permissions.granted += ACCESS_BACKGROUND_LOCATION

        screen.returnedToForeground()

        assertEquals("Ubicación en segundo plano: concedido", permissionRow(screen, "Ubicación en segundo plano"))
    }

    @Test
    fun `TC-010 revocation while away shows on return to foreground`() {
        val permissions = FakePermissionState(POST_NOTIFICATIONS)
        val screen = StatusScreen(app, permissions, emptyQueue)
        screen.shown()
        permissions.granted -= POST_NOTIFICATIONS

        screen.returnedToForeground()

        assertEquals("Notificaciones: no concedido", permissionRow(screen, "Notificaciones"))
    }

    @Test
    fun `TC-011 no update while in foreground`() {
        val permissions = FakePermissionState()
        val screen = StatusScreen(app, permissions, emptyQueue)
        screen.shown()

        permissions.granted += ACCESS_BACKGROUND_LOCATION

        assertEquals("Ubicación en segundo plano: no concedido", permissionRow(screen, "Ubicación en segundo plano"))
    }

    @Test
    fun `TC-012 repeated return to foreground is idempotent`() {
        val permissions = FakePermissionState(ACCESS_FINE_LOCATION, ACCESS_COARSE_LOCATION, POST_NOTIFICATIONS)
        val screen = StatusScreen(app, permissions, emptyQueue)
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

    // TC-110: the checklist step FR-OFFQUEUE-032 replaces ("sin datos" while nothing is sent);
    // its automated part is the first read below, the README text is checked at review (TC-107).
    @Test
    fun `TC-101 queue values are read when the screen is presented`() = queueTest {
        val screen = StatusScreen(app, FakePermissionState(), queue) { ZoneId.of("UTC") }
        screen.shown()
        val first = queueRows(screen)
        at(T0 + 60_000L)
        enqueue(R1)

        screen.returnedToForeground()

        assertEquals(
            listOf(
                listOf("Último envío al server: sin datos", "Elementos en cola: 0"),
                listOf("Último envío al server: 09/09/2001 01:47", "Elementos en cola: 0"),
            ),
            listOf(first, queueRows(screen)),
        )
    }

    @Test
    fun `TC-101 without network the screen shows the queued elements`() = queueTest {
        val screen = StatusScreen(app, FakePermissionState(), queue) { ZoneId.of("UTC") }
        screen.shown()
        loseNetwork()
        at(T0 + 60_000L)
        enqueue(R1)

        screen.returnedToForeground()

        assertEquals(
            listOf("Último envío al server: sin datos", "Elementos en cola: 2"),
            queueRows(screen),
        )
    }
}
