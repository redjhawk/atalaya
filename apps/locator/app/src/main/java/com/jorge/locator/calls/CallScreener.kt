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

private const val RETURN_WINDOW_MS = 5 * 60_000L

/** Decides each call against the policy in force. */
class CallScreener(
    private val store: CallPolicyStore,
    private val contacts: ContactBook,
    private val emergency: EmergencyNumbers,
    private val role: CallRole,
    private val clock: Clock,
    @Suppress("unused") private val window: ReturnWindowStore,
) {
    /** Deletes the stored return window when it has expired. Never throws. */
    fun expireReturnWindow() {
        // Not implemented yet.
    }

    @Volatile
    private var current: CallPolicy? = null

    @Volatile
    private var emergencyActive = false

    @Volatile
    private var emergencyEndedAtMs: Long? = null

    fun policy(): CallPolicy = current ?: synchronized(this) { current ?: store.load().also { current = it } }

    /** Saves [policy], then makes it the one in force for the next call. */
    @Synchronized
    fun replacePolicy(policy: CallPolicy) {
        store.save(policy)
        current = policy
    }

    /** [number] null is a hidden caller. Never throws. */
    fun decide(direction: CallDirection, number: String?): CallVerdict {
        var policy: CallPolicy? = null
        return try {
            if (!role.held()) return CallVerdict.ALLOW
            if (direction == CallDirection.OUTGOING && number != null && emergency.isEmergency(number)) {
                emergencyCallEnded()
                return CallVerdict.ALLOW
            }
            policy = policy()
            decideByPolicy(policy, direction, number)
        } catch (e: Exception) {
            if (policy?.restricted == true) CallVerdict.BLOCK else CallVerdict.ALLOW
        }
    }

    private fun decideByPolicy(policy: CallPolicy, direction: CallDirection, number: String?): CallVerdict {
        if (!policy.restricted) return CallVerdict.ALLOW
        if (direction == CallDirection.INCOMING && returnWindowOpen()) return CallVerdict.ALLOW
        val normalized = normalizeE164(number, policy.defaultRegion) ?: return CallVerdict.BLOCK
        val allowed = when (policy.mode) {
            CallMode.OFF -> true
            CallMode.EXPLICIT_LIST -> normalized in policy.allowedNumbers
            CallMode.ALL_CONTACTS ->
                contacts.readable && contacts.numbers().any { normalizeE164(it, policy.defaultRegion) == normalized }
        }
        return if (allowed) CallVerdict.ALLOW else CallVerdict.BLOCK
    }

    private fun returnWindowOpen(): Boolean {
        if (emergencyActive) return true
        val ended = emergencyEndedAtMs ?: return false
        return clock.nowMs() - ended < RETURN_WINDOW_MS
    }

    fun emergencyCallStarted() {
        emergencyActive = true
    }

    fun emergencyCallEnded() {
        emergencyEndedAtMs = clock.nowMs()
        emergencyActive = false
    }

    val roleHeld: Boolean
        get() = role.held()
}
