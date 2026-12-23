package com.jorge.locator.calls

import com.jorge.locator.queue.writeAtomically
import java.io.File
import java.io.IOException

/** The saved call policy, `call-policy.json` in [dir]. */
class CallPolicyStore(private val dir: File) {
    private val file = File(dir, FILE)

    /** The saved policy; [CallPolicy.DEFAULT] when it is missing, unreadable or not the policy shape. */
    fun load(): CallPolicy = try {
        if (file.isFile) parseCallPolicy(file.readText()) ?: CallPolicy.DEFAULT else CallPolicy.DEFAULT
    } catch (e: IOException) {
        CallPolicy.DEFAULT
    }

    /** Saves [policy]; a failed write is ignored (the screener keeps it in memory). */
    fun save(policy: CallPolicy) {
        try {
            writeAtomically(file, encodeCallPolicy(policy))
        } catch (e: IOException) {
            // Kept in memory only.
        }
    }

    private companion object {
        const val FILE = "call-policy.json"
    }
}
