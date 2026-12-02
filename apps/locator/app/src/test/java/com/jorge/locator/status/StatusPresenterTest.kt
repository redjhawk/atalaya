package com.jorge.locator.status

import android.Manifest.permission.ACCESS_BACKGROUND_LOCATION
import android.Manifest.permission.ACCESS_COARSE_LOCATION
import android.Manifest.permission.ACCESS_FINE_LOCATION
import android.Manifest.permission.POST_NOTIFICATIONS
import com.jorge.locator.FakePermissionState
import com.jorge.locator.FakeQueueStatus
import com.jorge.locator.queue.QueueStatus
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.ZoneId
import java.util.Locale

class StatusPresenterTest {
    private val app = AppInfo("Atalaya Locator", "0.1.0")
    private val originalLocale: Locale = Locale.getDefault()
    private val utc: ZoneId = ZoneId.of("UTC")

    @After
    fun restoreLocale() {
        Locale.setDefault(originalLocale)
    }

    private fun present(
        permissions: PermissionState,
        appInfo: AppInfo = app,
        queue: QueueStatus = FakeQueueStatus(null, 0),
        zone: ZoneId = utc,
    ): StatusContent = presentStatus(appInfo, permissions, queue, zone)

    private fun texts(content: StatusContent): List<String> =
        listOf(content.appName, content.versionText) +
            content.sections.flatMap { section -> listOf(section.title) + section.rows.map { it.text } }

    private fun permissionRows(content: StatusContent): List<String> =
        content.sections.firstOrNull { it.title == "Permisos" }?.rows.orEmpty().map { it.text }

    private fun connectionRows(content: StatusContent): List<String> =
        content.sections.firstOrNull { it.title == "Alta y conexión" }?.rows.orEmpty().map { it.text }

    private fun lastSendRow(content: StatusContent): String? =
        connectionRows(content).firstOrNull { it.startsWith("Último envío al server:") }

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
        "Elementos en cola: 0",
    )

    @Test
    fun `TC-001 shows app name and version from app info`() {
        val shown = texts(present(FakePermissionState()))

        assertTrue(shown.any { "Atalaya Locator" in it } && shown.any { "0.1.0" in it })
    }

    @Test
    fun `TC-001 version comes from app info not a literal`() {
        val shown = texts(present(FakePermissionState(), AppInfo("Atalaya Locator", "9.9.9")))

        assertTrue(shown.any { "9.9.9" in it } && shown.none { "0.1.0" in it })
    }

    @Test
    fun `TC-002 mixed permissions show each independently`() {
        assertEquals(tc002Rows, permissionRows(present(tc002Permissions)))
    }

    @Test
    fun `TC-003 no permission granted shows all not granted`() {
        assertEquals(
            listOf(
                "Ubicación precisa: no concedido",
                "Ubicación en segundo plano: no concedido",
                "Notificaciones: no concedido",
            ),
            permissionRows(present(FakePermissionState())),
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
            permissionRows(present(all)),
        )
    }

    @Test
    fun `TC-005 approximate only location is not precise`() {
        val rows = permissionRows(present(FakePermissionState(ACCESS_COARSE_LOCATION)))

        assertEquals("Ubicación precisa: no concedido", rows.firstOrNull { it.startsWith("Ubicación precisa:") })
    }

    @Test
    fun `TC-006 connection rows show no data and an empty queue with all permissions granted`() {
        val all = FakePermissionState(
            ACCESS_FINE_LOCATION,
            ACCESS_COARSE_LOCATION,
            ACCESS_BACKGROUND_LOCATION,
            POST_NOTIFICATIONS,
        )

        assertEquals(noDataRows, connectionRows(present(all)))
    }

    @Test
    fun `TC-006 connection rows show no data and an empty queue with no permission granted`() {
        assertEquals(noDataRows, connectionRows(present(FakePermissionState())))
    }

    @Test
    fun `TC-007 English device language still shows Spanish`() {
        Locale.setDefault(Locale.ENGLISH)

        val content = present(tc002Permissions)

        assertEquals(tc002Rows + noDataRows, permissionRows(content) + connectionRows(content))
    }

    @Test
    fun `TC-007 French device language still shows Spanish`() {
        Locale.setDefault(Locale.FRENCH)

        val content = present(tc002Permissions)

        assertEquals(tc002Rows + noDataRows, permissionRows(content) + connectionRows(content))
    }

    @Test
    fun `TC-007 non Spanish device language shows no English texts`() {
        Locale.setDefault(Locale.ENGLISH)

        val shown = texts(present(tc002Permissions)).joinToString("\n").lowercase(Locale.ROOT)

        assertFalse(listOf("granted", "denied", "no data").any { it in shown })
    }

    @Test
    fun `TC-008 content is only name version and seven rows with no actions`() {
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
                        StatusRow("Elementos en cola", "0"),
                    ),
                ),
            ),
        )

        assertEquals(expected, present(FakePermissionState()))
    }

    @Test
    fun `TC-099 last send in the device time zone and queued elements are shown`() {
        val content = present(
            FakePermissionState(),
            queue = FakeQueueStatus(1_796_152_500_000L, 7),
            zone = ZoneId.of("Europe/Madrid"),
        )

        assertEquals(
            listOf("Último envío al server: 01/12/2026 20:15", "Elementos en cola: 7"),
            connectionRows(content).filter { it.startsWith("Último envío") || it.startsWith("Elementos") },
        )
    }

    private fun lastSendIn(zone: String, instantMs: Long): String? {
        Locale.setDefault(Locale.ENGLISH)
        return lastSendRow(
            present(FakePermissionState(), queue = FakeQueueStatus(instantMs, 0), zone = ZoneId.of(zone)),
        )
    }

    @Test
    fun `TC-100 time is day month year hours and minutes in UTC`() {
        assertEquals("Último envío al server: 01/12/2026 19:15", lastSendIn("UTC", 1_796_152_500_000L))
    }

    @Test
    fun `TC-100 day month hour and minute are zero padded`() {
        assertEquals("Último envío al server: 05/01/2026 08:07", lastSendIn("UTC", 1_767_600_420_000L))
    }

    @Test
    fun `TC-100 local date crosses the year`() {
        assertEquals("Último envío al server: 01/01/2027 00:30", lastSendIn("Europe/Madrid", 1_798_759_800_000L))
    }
}

class StatusPresenterEnrolmentTest {
    private val app = AppInfo("Atalaya Locator", "0.1.0")
    private val utc: ZoneId = ZoneId.of("UTC")

    private fun enrolmentRows(info: EnrolmentInfo?): List<String>? =
        presentStatus(app, com.jorge.locator.FakePermissionState(), com.jorge.locator.FakeQueueStatus(null, 0), utc, info)
            .sections.firstOrNull { it.title == "Alta del device" }?.rows?.map { it.text }

    @Test
    fun `the enrolment section shows each state, the device id and the API`() {
        val id = "3f2a5c1e-9b7d-4e2f-8a6c-1d0e9f8b7a65-xcover5"
        assertEquals(
            listOf("Alta: sin alta", "Id del device: $id", "Device API: sin configurar", "Envío al server: detenido hasta completar el alta"),
            enrolmentRows(EnrolmentInfo(com.jorge.locator.enrolment.EnrolmentState.NotStarted, id, null)),
        )
        assertEquals(
            listOf(
                "Alta: falta el certificado", "Id del device: sin datos", "Device API: https://api.example.invalid",
                "Envío al server: detenido hasta completar el alta",
            ),
            enrolmentRows(
                EnrolmentInfo(com.jorge.locator.enrolment.EnrolmentState.AwaitingCertificate, null, "https://api.example.invalid"),
            ),
        )
        assertEquals(
            listOf(
                "Alta: completa, válida hasta 01/01/2030 00:00",
                "Id del device: $id",
                "Device API: https://api.example.invalid",
                "Envío al server: activo, con el certificado de cliente",
                "Huella del certificado: ab12",
            ),
            enrolmentRows(
                EnrolmentInfo(
                    com.jorge.locator.enrolment.EnrolmentState.Complete("ab12", 1_893_456_000_000L),
                    id,
                    "https://api.example.invalid",
                ),
            ),
        )
    }

    @Test
    fun `a complete enrolment without a device API does not send`() {
        val rows = enrolmentRows(
            EnrolmentInfo(com.jorge.locator.enrolment.EnrolmentState.Complete("ab12", 1_893_456_000_000L), "id", null),
        )
        assertEquals(true, rows?.contains("Envío al server: detenido hasta completar el alta"))
    }

    @Test
    fun `without enrolment info there is no enrolment section`() {
        assertEquals(null, enrolmentRows(null))
    }
}

class StatusPresenterChannelTest {
    private fun channelRow(state: com.jorge.locator.commands.ChannelState?): String? =
        presentStatus(
            AppInfo("Atalaya Locator", "0.1.0"),
            com.jorge.locator.FakePermissionState(),
            com.jorge.locator.FakeQueueStatus(null, 0),
            ZoneId.of("UTC"),
            channel = state,
        ).sections.flatMap { it.rows }.firstOrNull { it.label == "Conexión de comandos" }?.text

    @Test
    fun `the command connection row shows the state of the channel`() {
        assertEquals("Conexión de comandos: sin datos", channelRow(null))
        assertEquals("Conexión de comandos: conectada", channelRow(com.jorge.locator.commands.ChannelState.CONNECTED))
        assertEquals("Conexión de comandos: conectando", channelRow(com.jorge.locator.commands.ChannelState.CONNECTING))
        assertEquals(
            "Conexión de comandos: desconectada, reconectando",
            channelRow(com.jorge.locator.commands.ChannelState.DISCONNECTED),
        )
        assertEquals("Conexión de comandos: sin alta", channelRow(com.jorge.locator.commands.ChannelState.NOT_ENROLLED))
    }
}
