package com.jorge.locator.calls

import com.jorge.locator.commands.CallPolicyCommandHandler
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/** Brings the server's call policy in: at service start and on `UPDATE_CALL_POLICY`. */
class CallPolicies(
    private val screener: CallScreener,
    private val fetch: suspend () -> CallPolicy?,
) : CallPolicyCommandHandler {
    private val mutex = Mutex()

    /** Requests the policy and applies it; a failure keeps the saved one. Never throws. */
    suspend fun onServiceStarted() {
        apply()
    }

    /** `true` when the policy was received and applied, unless it restricts calls and the role is missing. */
    override suspend fun updatePolicy(): Boolean {
        val policy = apply() ?: return false
        return !(policy.restricted && !screener.roleHeld)
    }

    private suspend fun apply(): CallPolicy? = mutex.withLock {
        val policy = try {
            fetch()
        } catch (e: kotlinx.coroutines.CancellationException) {
            throw e
        } catch (e: Exception) {
            null
        }
        policy?.also { screener.replacePolicy(it) }
    }
}
