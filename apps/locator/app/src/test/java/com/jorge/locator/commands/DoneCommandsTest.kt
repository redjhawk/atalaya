package com.jorge.locator.commands

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File

class DoneCommandsTest {
    @get:Rule
    val tmp = TemporaryFolder()

    @Test
    fun `a recorded status survives a new process`() {
        DoneCommands(tmp.root).record(5, "ok")
        DoneCommands(tmp.root).record(6, "error")

        val done = DoneCommands(tmp.root)
        assertEquals("ok", done.status(5))
        assertEquals("error", done.status(6))
        assertNull(done.status(7))
    }

    @Test
    fun `only the last 200 ids are kept`() {
        val done = DoneCommands(tmp.root)
        (1L..201L).forEach { done.record(it, "ok") }

        val again = DoneCommands(tmp.root)
        assertNull(again.status(1))
        assertEquals("ok", again.status(2))
        assertEquals("ok", again.status(201))
    }

    @Test
    fun `unreadable lines are skipped`() {
        File(tmp.root, DoneCommands.FILE).writeText("x ok\n8 maybe\n9 ok\n\n10\n")

        val done = DoneCommands(tmp.root)
        assertNull(done.status(8))
        assertEquals("ok", done.status(9))
    }
}
