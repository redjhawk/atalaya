package com.jorge.locator.location

import java.io.File

class LastFixCache(private val dir: File) {
    val file: File = File(dir, "last.json")

    // TODO(issue #26): stub, implementation pending.
    fun write(fix: Fix?): Boolean = false
}
