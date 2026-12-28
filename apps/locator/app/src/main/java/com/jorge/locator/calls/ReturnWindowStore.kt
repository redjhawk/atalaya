package com.jorge.locator.calls

import com.jorge.locator.queue.writeAtomically
import java.io.File
import java.io.IOException

/** The end of the emergency return window, `emergency-window.txt` in [dir]. */
class ReturnWindowStore(private val dir: File) {
    private val file = File(dir, FILE)

    /** The end instant in epoch ms; null when there is none or it is not readable. Never throws. */
    fun load(): Long? = try {
        if (file.isFile) file.readText().trim().toLongOrNull()?.takeIf { it > 0 } else null
    } catch (e: Exception) {
        null
    }

    /** Saves [endMs] as the whole content of the file; a failed write is ignored. */
    fun save(endMs: Long) {
        try {
            writeAtomically(file, endMs.toString())
        } catch (e: IOException) {
            // Kept in memory only.
        }
    }

    /** Deletes the file; a failure is ignored. */
    fun clear() {
        try {
            file.delete()
        } catch (e: SecurityException) {
            // Ignored: the window is closed in memory.
        }
    }

    private companion object {
        const val FILE = "emergency-window.txt"
    }
}
