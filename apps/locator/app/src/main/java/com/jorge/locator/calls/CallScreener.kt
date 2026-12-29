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

private const val RETURN_WINDOW_MS = 2 * 60 * 60_000L

/** Decides each call against the policy in force. */
class CallScreener(
    private val store: CallPolicyStore,
    private val contacts: ContactBook,
    private val emergency: EmergencyNumbers,
    private val role: CallRole,
    private val clock: Clock,
    private val window: ReturnWindowStore,
) {
    @Volatile
    private var current: CallPolicy? = null

    @Volatile
    private var windowLoaded = false

    @Volatile
    private var windowEndMs: Long? = null

    fun policy(): CallPolicy = current ?: synchronized(this) { current ?: store.load().also { current = it } }

    /** Saves [policy], then makes it the one in force for the next call. */
    @Synchronized
    fun replacePolicy(policy: CallPolicy) {
        store.save(policy)
        current = policy
    }

    /** Allows the outgoing call to [e164] of the alert being made, whatever the policy (FR-ANTIALERT-050). */
    fun allowAlertCall(e164: String) {
        alertCall = e164
    }

    fun clearAlertCall() {
        alertCall = null
    }

    @Volatile
    private var alertCall: String? = null

    /** [number] null is a hidden caller. Never throws. */
    fun decide(direction: CallDirection, number: String?): CallVerdict {
        var policy: CallPolicy? = null
        return try {
            if (direction == CallDirection.OUTGOING && isAlertCall(number)) return CallVerdict.ALLOW
            if (!role.held()) return CallVerdict.ALLOW
            if (direction == CallDirection.OUTGOING && number != null && emergency.isEmergency(number)) {
                openReturnWindow()
                return CallVerdict.ALLOW
            }
            policy = policy()
            decideByPolicy(policy, direction, number)
        } catch (e: Exception) {
            if (policy?.restricted == true) CallVerdict.BLOCK else CallVerdict.ALLOW
        }
    }

    private fun isAlertCall(number: String?): Boolean {
        val allowed = alertCall ?: return false
        return number != null && normalizeE164(number, policy().defaultRegion) == allowed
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

    /** Deletes the stored return window when it has expired. Never throws. */
    fun expireReturnWindow() {
        try {
            returnWindowOpen()
        } catch (e: Exception) {
            // The window is checked again on the next incoming call.
        }
    }

    /** Starts the window at this dial: it ends [RETURN_WINDOW_MS] from now, never earlier than the stored end. */
    private fun openReturnWindow() {
        try {
            synchronized(this) {
                val end = maxOf(clock.nowMs() + RETURN_WINDOW_MS, windowEnd() ?: 0L)
                window.save(end)
                windowEndMs = end
            }
        } catch (e: Exception) {
            // A storage failure never changes the verdict of an emergency call.
        }
    }

    private fun windowEnd(): Long? {
        if (windowLoaded) return windowEndMs
        return synchronized(this) {
            if (!windowLoaded) {
                windowEndMs = window.load()
                windowLoaded = true
            }
            windowEndMs
        }
    }

    private fun returnWindowOpen(): Boolean {
        val end = windowEnd() ?: return false
        if (clock.nowMs() < end) return true
        synchronized(this) {
            if (windowEndMs == end) {
                window.clear()
                windowEndMs = null
            }
        }
        return false
    }

    val roleHeld: Boolean
        get() = role.held()
}
