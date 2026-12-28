package com.jorge.locator.calls

import java.io.File

/** The end of the emergency return window, `emergency-window.txt` in [dir]. */
class ReturnWindowStore(private val dir: File) {
    /** The end instant in epoch ms; null when there is none or it is not readable. Never throws. */
    fun load(): Long? = null

    /** Saves [endMs] as the whole content of the file; a failed write is ignored. */
    fun save(endMs: Long) {
        // Not implemented yet.
    }

    /** Deletes the file; a failure is ignored. */
    fun clear() {
        // Not implemented yet.
    }
}
