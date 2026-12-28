package com.jorge.locator.alerts

import com.jorge.locator.location.Clock
import com.jorge.locator.location.Fix

/** The newest fix the device already has; no new fix is requested. */
fun interface LastFix {
    fun latest(): Fix?
}

sealed interface SendOutcome {
    /** Every part was handed to the network at [atMs] (device clock). */
    data class Sent(val atMs: Long) : SendOutcome

    data class Failed(val reason: Reason) : SendOutcome
}

/** Sends one SMS, split in parts when it is long. */
fun interface SmsSender {
    fun send(number: String, text: String): SendOutcome
}

sealed interface DialOutcome {
    /** Dialing started at [startMs] (device clock). */
    data class Dialing(val startMs: Long) : DialOutcome

    data class Failed(val reason: Reason) : DialOutcome
}

interface Dialer {
    fun dial(number: String): DialOutcome

    fun hangUp()
}

/** Waits until [clock] reaches [atMs]. */
fun interface Pause {
    suspend fun until(clock: Clock, atMs: Long)
}

/** The exact alarm of the activation end. */
interface EndAlarm {
    fun arm(atMs: Long)

    fun cancel()
}

/** Lets the call policy allow the alert call being made (FR-ANTIALERT-050). */
interface AlertCallGuard {
    fun allow(number: String)

    fun clear()
}
