package com.jorge.locator.calls

import com.jorge.locator.commands.CallPolicyCommandHandler

/** Brings the server's call policy in: at service start and on `UPDATE_CALL_POLICY`. */
class CallPolicies(
    private val screener: CallScreener,
    private val fetch: suspend () -> CallPolicy?,
) : CallPolicyCommandHandler {
    suspend fun onServiceStarted() {
        TODO("not implemented")
    }

    override suspend fun updatePolicy(): Boolean = TODO("not implemented")
}
