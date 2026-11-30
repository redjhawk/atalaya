package com.jorge.locator.status

import android.Manifest.permission.ACCESS_BACKGROUND_LOCATION
import android.Manifest.permission.ACCESS_COARSE_LOCATION
import android.Manifest.permission.ACCESS_FINE_LOCATION
import android.Manifest.permission.POST_NOTIFICATIONS
import com.jorge.locator.FakePermissionState
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.Locale

class StatusPresenterTest {
    private val app = AppInfo("Atalaya Locator", "0.1.0")
    private val originalLocale: Locale = Locale.getDefault()

    @After
    fun restoreLocale() {
        Locale.setDefault(originalLocale)
    }

    private fun texts(content: StatusContent): List<String> =
        listOf(content.appName, content.versionText) +
            content.sections.flatMap { section -> listOf(section.title) + section.rows.map { it.text } }

    private fun permissionRows(content: StatusContent): List<String> =
        content.sections.firstOrNull { it.title == "Permisos" }?.rows.orEmpty().map { it.text }

    private fun connectionRows(content: StatusContent): List<String> =
        content.sections.firstOrNull { it.title == "Alta y conexión" }?.rows.orEmpty().map { it.text }

    private val tc002Permissions get() =
        FakePermissionState(ACCESS_FINE_LOCATION, ACCESS_COARSE_LOCATION, POST_NOTIFICATIONS)

    private val tc002Rows = listOf(
        "Ubicación precisa: concedido",
        "Ubicación en segundo plano: no concedido",
        "Notificaciones: concedido",
    )

    private val noDataRows = listOf(
        "Último fix: sin datos",
        "Último envío al server: sin datos",
        "Conexión de comandos: sin datos",
    )

    @Test
    fun `TC-001 shows app name and version from app info`() {
        val shown = texts(presentStatus(app, FakePermissionState()))

        assertTrue(shown.any { "Atalaya Locator" in it } && shown.any { "0.1.0" in it })
    }

    @Test
    fun `TC-001 version comes from app info not a literal`() {
        val shown = texts(presentStatus(AppInfo("Atalaya Locator", "9.9.9"), FakePermissionState()))

        assertTrue(shown.any { "9.9.9" in it } && shown.none { "0.1.0" in it })
    }

    @Test
    fun `TC-002 mixed permissions show each independently`() {
        assertEquals(tc002Rows, permissionRows(presentStatus(app, tc002Permissions)))
    }

    @Test
    fun `TC-003 no permission granted shows all not granted`() {
        assertEquals(
            listOf(
                "Ubicación precisa: no concedido",
                "Ubicación en segundo plano: no concedido",
                "Notificaciones: no concedido",
            ),
            permissionRows(presentStatus(app, FakePermissionState())),
        )
    }

    @Test
    fun `TC-004 all permissions granted show all granted`() {
        val all = FakePermissionState(
            ACCESS_FINE_LOCATION,
            ACCESS_COARSE_LOCATION,
            ACCESS_BACKGROUND_LOCATION,
            POST_NOTIFICATIONS,
        )

        assertEquals(
            listOf(
                "Ubicación precisa: concedido",
                "Ubicación en segundo plano: concedido",
                "Notificaciones: concedido",
            ),
            permissionRows(presentStatus(app, all)),
        )
    }

    @Test
    fun `TC-005 approximate only location is not precise`() {
        val rows = permissionRows(presentStatus(app, FakePermissionState(ACCESS_COARSE_LOCATION)))

        assertEquals("Ubicación precisa: no concedido", rows.firstOrNull { it.startsWith("Ubicación precisa:") })
    }

    @Test
    fun `TC-006 connection rows show no data with all permissions granted`() {
        val all = FakePermissionState(
            ACCESS_FINE_LOCATION,
            ACCESS_COARSE_LOCATION,
            ACCESS_BACKGROUND_LOCATION,
            POST_NOTIFICATIONS,
        )

        assertEquals(noDataRows, connectionRows(presentStatus(app, all)))
    }

    @Test
    fun `TC-006 connection rows show no data with no permission granted`() {
        assertEquals(noDataRows, connectionRows(presentStatus(app, FakePermissionState())))
    }

    @Test
    fun `TC-007 English device language still shows Spanish`() {
        Locale.setDefault(Locale.ENGLISH)

        val content = presentStatus(app, tc002Permissions)

        assertEquals(tc002Rows + noDataRows, permissionRows(content) + connectionRows(content))
    }

    @Test
    fun `TC-007 French device language still shows Spanish`() {
        Locale.setDefault(Locale.FRENCH)

        val content = presentStatus(app, tc002Permissions)

        assertEquals(tc002Rows + noDataRows, permissionRows(content) + connectionRows(content))
    }

    @Test
    fun `TC-007 non Spanish device language shows no English texts`() {
        Locale.setDefault(Locale.ENGLISH)

        val shown = texts(presentStatus(app, tc002Permissions)).joinToString("\n").lowercase(Locale.ROOT)

        assertFalse(listOf("granted", "denied", "no data").any { it in shown })
    }

    @Test
    fun `TC-008 content is only name version and six rows with no actions`() {
        val expected = StatusContent(
            appName = "Atalaya Locator",
            versionText = "Versión 0.1.0",
            sections = listOf(
                StatusSection(
                    "Permisos",
                    listOf(
                        StatusRow("Ubicación precisa", "no concedido"),
                        StatusRow("Ubicación en segundo plano", "no concedido"),
                        StatusRow("Notificaciones", "no concedido"),
                    ),
                ),
                StatusSection(
                    "Alta y conexión",
                    listOf(
                        StatusRow("Último fix", "sin datos"),
                        StatusRow("Último envío al server", "sin datos"),
                        StatusRow("Conexión de comandos", "sin datos"),
                    ),
                ),
            ),
        )

        assertEquals(expected, presentStatus(app, FakePermissionState()))
    }
}
