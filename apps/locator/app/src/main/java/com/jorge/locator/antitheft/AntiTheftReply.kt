package com.jorge.locator.antitheft

/** The answer of one anti-theft request: the state the server reported, or a failure. */
sealed interface AntiTheftReply {
    data class Active(val endsAtMs: Long) : AntiTheftReply

    data object Inactive : AntiTheftReply

    data object Failed : AntiTheftReply
}

/** The two anti-theft calls of the device API, already bound to the device. */
interface AntiTheftNetwork {
    suspend fun status(): AntiTheftReply

    suspend fun activate(): AntiTheftReply
}
