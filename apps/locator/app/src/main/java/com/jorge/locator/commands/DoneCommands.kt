package com.jorge.locator.commands

import com.jorge.locator.queue.writeAtomically
import java.io.File
import java.io.IOException

/**
 * The commands already carried out and the status they were acked with, kept in `files/commands-done` so that a
 * command delivered twice (over the connection and over HTTP, or again after a restart) runs only once. It keeps the
 * last [LIMIT] ids.
 */
class DoneCommands(dir: File) {
    private val file = File(dir, FILE)
    private val done: LinkedHashMap<Long, String> = read()

    @Synchronized
    fun status(id: Long): String? = done[id]

    @Synchronized
    fun record(id: Long, status: String) {
        done.remove(id)
        done[id] = status
        while (done.size > LIMIT) done.remove(done.keys.first())
        try {
            file.parentFile?.mkdirs()
            writeAtomically(file, done.entries.joinToString("") { "${it.key} ${it.value}\n" })
        } catch (e: IOException) {
            // Still remembered while the process lives.
        }
    }

    private fun read(): LinkedHashMap<Long, String> {
        val out = LinkedHashMap<Long, String>()
        val text = try {
            file.takeIf { it.exists() }?.readText()
        } catch (e: IOException) {
            null
        } ?: return out
        for (line in text.lines()) {
            val (id, status) = line.split(' ').takeIf { it.size == 2 } ?: continue
            val number = id.toLongOrNull() ?: continue
            if (status == CommandChannel.OK || status == CommandChannel.ERROR) out[number] = status
        }
        return out
    }

    companion object {
        const val FILE = "commands-done"
        const val LIMIT = 200
    }
}
