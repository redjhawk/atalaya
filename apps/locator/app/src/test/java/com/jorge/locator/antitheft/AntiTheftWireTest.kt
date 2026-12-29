package com.jorge.locator.antitheft

import org.junit.Assert.assertEquals
import org.junit.Test

class AntiTheftWireTest {
    @Test
    fun `TC-032 query and activation go through the shared client with the device id`() = antiTheftTest {
        api.statusAnswers += json(200, INACTIVE_BODY)
        api.activateAnswers += plain(503, "database unavailable\n")
        api.activateAnswers += json(201, ACTIVE_BODY)
        open()
        tapActivate()

        tapActivate()

        assertEquals(
            listOf(
                "GET $STATUS_PATH $IDENTITY_VALUE",
                "POST $ACTIVATE_PATH $IDENTITY_VALUE",
                "POST $ACTIVATE_PATH $IDENTITY_VALUE",
            ),
            api.requests.map { "${it.method} ${it.path} ${it.getHeader(IDENTITY_HEADER)}" },
        )
    }

    @Test
    fun `TC-032 the anti-theft code writes no log`() {
        val sources = locatorFile("src/main/java/com/jorge/locator/antitheft").walk().filter { it.extension == "kt" }
        val logging = listOf("Log.", "println", "printStackTrace", "Timber")

        val found = sources.flatMap { file -> logging.filter { it in file.readText() }.map { "${file.name}: $it" } }

        assertEquals(emptyList<String>(), found.toList())
    }

    @Test
    fun `TC-033 only the status query and the activation are ever requested`() = antiTheftTest(timeoutMs = 300) {
        api.statusAnswers += plain(500, "")
        api.statusAnswers += json(200, INACTIVE_BODY)
        api.activateAnswers += plain(503, "")
        api.activateAnswers += json(201, ACTIVE_BODY)
        api.statusAnswers += json(200, ACTIVE_BODY)
        open()
        tapRetry()
        tapActivate()
        tapActivate()
        foreground()
        advance(2 * 60 * 60 * 1000L)

        assertEquals(
            setOf("GET $STATUS_PATH", "POST $ACTIVATE_PATH") to null,
            api.methodsAndPaths.toSet() to section.button,
        )
    }

    @Test
    fun `TC-033 the anti-theft client has no deactivate, renew or delete call`() {
        val text = locatorFile("src/main/java/com/jorge/locator/antitheft").walk()
            .filter { it.extension == "kt" }.joinToString("\n") { it.readText() }

        val found = listOf("deactivate", "renew", ".delete(", "DELETE", ".put(").filter { it in text }

        assertEquals(emptyList<String>(), found)
    }
}
