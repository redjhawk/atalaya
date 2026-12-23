package com.jorge.locator.contacts

import java.io.File

/** `contact-sync.json` in [dir]: the last obtained default region and the next periodic sync time. */
@Suppress("UNUSED_PARAMETER")
class SyncStore(dir: File) {
    /** Last obtained default region, `ES` if none. */
    fun region(): String = ""

    fun saveRegion(region: String) = Unit

    /** Next periodic sync (ms since epoch), null if never accepted. */
    fun dueAt(): Long? = null

    fun saveDueAt(atMs: Long) = Unit
}
