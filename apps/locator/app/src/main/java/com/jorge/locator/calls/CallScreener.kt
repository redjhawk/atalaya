package com.jorge.locator.calls

import com.jorge.locator.location.Clock

enum class CallDirection { OUTGOING, INCOMING }

enum class CallVerdict { ALLOW, BLOCK }

/** The device contacts; [numbers] may throw. */
interface ContactBook {
    val readable: Boolean

    fun numbers(): List<String>
}

fun interface EmergencyNumbers {
    fun isEmergency(number: String): Boolean
}

fun interface CallRole {
    fun held(): Boolean
}

/** Decides each call against the policy in force. */
class CallScreener(
    private val store: CallPolicyStore,
    private val contacts: ContactBook,
    private val emergency: EmergencyNumbers,
    private val role: CallRole,
    private val clock: Clock,
) {
    fun policy(): CallPolicy = TODO("not implemented")

    fun replacePolicy(policy: CallPolicy) {
        TODO("not implemented")
    }

    /** [number] null is a hidden caller. Never throws. */
    fun decide(direction: CallDirection, number: String?): CallVerdict = TODO("not implemented")

    fun emergencyCallStarted() {
        TODO("not implemented")
    }

    fun emergencyCallEnded() {
        TODO("not implemented")
    }

    val roleHeld: Boolean
        get() = TODO("not implemented")
}
