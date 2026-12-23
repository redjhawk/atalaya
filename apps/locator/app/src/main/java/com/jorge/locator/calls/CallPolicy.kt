package com.jorge.locator.calls

/** The three modes of the call policy (FR-CALLPOLICY). */
enum class CallMode { OFF, ALL_CONTACTS, EXPLICIT_LIST }

/** The call policy of this device: its mode, the allowed E.164 numbers and the region of national numbers. */
data class CallPolicy(val mode: CallMode, val allowedNumbers: List<String>, val defaultRegion: String) {
    val restricted: Boolean
        get() = mode != CallMode.OFF

    companion object {
        val DEFAULT = CallPolicy(CallMode.OFF, emptyList(), "ES")
    }
}

/** The policy in [text]; null when it is not the FR-CALLPOLICY shape. */
fun parseCallPolicy(text: String): CallPolicy? = TODO("not implemented")

fun encodeCallPolicy(policy: CallPolicy): String = TODO("not implemented")
