package com.jorge.locator.antitheft

import com.jorge.locator.FakePermissionState
import com.jorge.locator.FakeQueueStatus
import com.jorge.locator.status.AntiTheftButton
import com.jorge.locator.status.AntiTheftView
import com.jorge.locator.status.AppInfo
import com.jorge.locator.status.StatusScreen
import com.jorge.locator.status.presentAntiTheft
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Test
import java.time.ZoneOffset
import java.util.Locale

class AntiTheftPresentationTest {
    private val defaultLocale = Locale.getDefault()

    @After
    fun restoreLocale() = Locale.setDefault(defaultLocale)

    private val allViews = listOf(
        AntiTheftView.Consulting,
        AntiTheftView.Active(ENDS_AT),
        AntiTheftView.Inactive(),
        AntiTheftView.QueryFailed,
        AntiTheftView.Activating,
        AntiTheftView.Inactive(failed = true),
    )

    @Test
    fun `TC-017 every state shows the section with one line and at most the expected button`() {
        val shown = allViews.map { presentAntiTheft(it, PLUS_TWO) }

        assertEquals(listOf(CONSULTING, ACTIVE_1405, INACTIVE, QUERY_FAILED, ACTIVATING, ACTIVATION_FAILED), shown)
    }

    @Test
    fun `TC-017 the status screen carries the anti-theft section of the current view`() {
        var view: AntiTheftView = AntiTheftView.Consulting
        val screen = StatusScreen(
            AppInfo("Atalaya Locator", "0.1.0"),
            FakePermissionState(),
            FakeQueueStatus(null, 0),
            antiTheft = { view },
        ) { PLUS_TWO }
        screen.shown()
        val first = screen.content?.antiTheft
        view = AntiTheftView.Inactive()

        screen.returnedToForeground()

        assertEquals(listOf(CONSULTING, INACTIVE), listOf(first, screen.content?.antiTheft))
    }

    @Test
    fun `TC-018 texts are Spanish whatever the default locale`() {
        val texts = listOf(Locale.ENGLISH, Locale.JAPANESE).map { locale ->
            Locale.setDefault(locale)
            allViews.map { presentAntiTheft(it, PLUS_TWO) }.flatMap { listOfNotNull(it.line, it.notice) } +
                AntiTheftButton.values().map { it.label }
        }
        val expected = listOf(
            "Modo antirrobo: consultando…",
            "Modo antirrobo: activo hasta 14:05",
            "Modo antirrobo: inactivo",
            "Modo antirrobo: no se pudo consultar",
            "Modo antirrobo: activando…",
            "Modo antirrobo: inactivo",
            "No se pudo activar el modo antirrobo",
            "Activar modo antirrobo",
            "Reintentar",
        )

        assertEquals(listOf(expected, expected), texts)
    }

    @Test
    fun `TC-022 the end time is HH mm in the given zone without date or AM PM`() {
        val lateUtc = 1_893_542_340_000L // 2030-01-01T23:59:00Z
        val afternoonUtc = 1_893_503_220_000L // 2030-01-01T13:07:00Z
        val lines = listOf(
            presentAntiTheft(AntiTheftView.Active(lateUtc), ZoneOffset.UTC).line,
            presentAntiTheft(AntiTheftView.Active(lateUtc), PLUS_TWO).line,
            presentAntiTheft(AntiTheftView.Active(afternoonUtc), ZoneOffset.UTC).line,
        )

        assertEquals(
            listOf(
                "Modo antirrobo: activo hasta 23:59",
                "Modo antirrobo: activo hasta 01:59",
                "Modo antirrobo: activo hasta 13:07",
            ),
            lines,
        )
    }

    @Test
    fun `TC-022 the end time ignores a 12-hour default locale`() {
        Locale.setDefault(Locale.US)

        val line = presentAntiTheft(AntiTheftView.Active(1_893_503_220_000L), ZoneOffset.UTC).line

        assertEquals("Modo antirrobo: activo hasta 13:07", line)
    }
}
