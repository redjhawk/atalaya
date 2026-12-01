package com.jorge.locator.location

import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import java.io.File
import java.io.IOException
import java.nio.file.Files
import java.nio.file.StandardCopyOption.ATOMIC_MOVE
import java.nio.file.StandardCopyOption.REPLACE_EXISTING

/** The last one-shot result in `dir/last.json`, replaced atomically on every write. */
class LastFixCache(private val dir: File) {
    val file: File = File(dir, "last.json")
    private val tmp: File = File(dir, "last.json.tmp")

    /** Writes [fix], or `{"error":"no_fix"}` when null. Returns false when the file cannot be written; never throws. */
    fun write(fix: Fix?): Boolean {
        val text = fix?.let { Json.encodeToString(it) } ?: NO_FIX
        return try {
            Files.write(tmp.toPath(), text.toByteArray(Charsets.UTF_8))
            Files.move(tmp.toPath(), file.toPath(), ATOMIC_MOVE, REPLACE_EXISTING)
            true
        } catch (e: IOException) {
            discardTmp()
            false
        } catch (e: SecurityException) {
            discardTmp()
            false
        }
    }

    private fun discardTmp() {
        runCatching { Files.deleteIfExists(tmp.toPath()) }
    }

    private companion object {
        const val NO_FIX = """{"error":"no_fix"}"""
    }
}
