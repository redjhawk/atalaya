package com.jorge.locator.contacts

import com.jorge.locator.queue.writeAtomically
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import java.io.File
import java.io.IOException

/** `contact-sync.json` in [dir]: the last obtained default region and the next periodic sync time. */
class SyncStore(dir: File) {
    private val file = File(dir, FILE)
    private var state: Saved = load()

    /** Last obtained default region, `ES` if none. */
    @Synchronized
    fun region(): String = state.region ?: DEFAULT_REGION

    @Synchronized
    fun saveRegion(region: String) = save(state.copy(region = region))

    /** Next periodic sync (ms since epoch), null if never accepted. */
    @Synchronized
    fun dueAt(): Long? = state.dueAt

    @Synchronized
    fun saveDueAt(atMs: Long) = save(state.copy(dueAt = atMs))

    private fun load(): Saved = try {
        if (file.isFile) Json.decodeFromString<Saved>(file.readText()) else Saved()
    } catch (e: IOException) {
        Saved()
    } catch (e: SerializationException) {
        Saved()
    } catch (e: IllegalArgumentException) {
        Saved()
    }

    private fun save(next: Saved) {
        state = next
        try {
            writeAtomically(file, Json.encodeToString(next))
        } catch (e: IOException) {
            // Kept in memory only.
        }
    }

    @Serializable
    private data class Saved(
        val region: String? = null,
        @SerialName("due_at") val dueAt: Long? = null,
    )

    private companion object {
        const val FILE = "contact-sync.json"
        const val DEFAULT_REGION = "ES"
    }
}
