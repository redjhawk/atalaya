package com.jorge.locator.antitheft

import com.jorge.locator.queue.writeAtomically
import java.io.File
import java.io.IOException

/** The known anti-theft state saved in `anti-theft.json` under [dir]. */
class AntiTheftStore(private val dir: File) {
    private val file = File(dir, FILE)

    /** The saved state; [AntiTheftState.NONE] when it is missing, unreadable or not the shape. */
    fun load(): AntiTheftState = try {
        if (file.isFile) parseAntiTheftState(file.readText()) ?: AntiTheftState.NONE else AntiTheftState.NONE
    } catch (e: IOException) {
        AntiTheftState.NONE
    }

    /** Saves [state]; a failed write is ignored (kept in memory by [AntiTheft]). */
    fun save(state: AntiTheftState) {
        try {
            writeAtomically(file, """{"active":${state.active},"ends_at":${state.endsAt}}""")
        } catch (e: IOException) {
            // Kept in memory only.
        }
    }

    private companion object {
        const val FILE = "anti-theft.json"
    }
}
