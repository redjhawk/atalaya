package com.jorge.locator.location

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.withTimeoutOrNull

/**
 * One fix attempt with a time limit: high-accuracy first, then a recent last known position, then the network
 * location, else no fix. Produces one [Report] and writes the result to the [cache].
 */
class OneShot(
    private val source: LocationSource,
    private val device: DeviceState,
    private val cache: LastFixCache,
    private val clock: Clock,
    private val scope: CoroutineScope,
    private val onReport: (Report) -> Unit = {},
) {
    private var inFlight: Deferred<Report>? = null

    /** Joins the one-shot in flight, or starts a new one when there is none. */
    @Synchronized
    fun request(): Deferred<Report> {
        inFlight?.takeIf { !it.isCompleted }?.let { return it }
        return scope.async { runOnce() }.also { inFlight = it }
    }

    private suspend fun runOnce(): Report {
        val deadline = clock.nowMs() + TIME_LIMIT_MS
        val fix = locate(deadline)
        val report = Report(fix, sampleNow())
        cache.write(fix)
        onReport(report)
        return report
    }

    private suspend fun locate(deadline: Long): Fix? = coroutineScope {
        val remaining = { (deadline - clock.nowMs()).coerceAtLeast(0) }
        val last = async { safely { source.lastKnown() } }
        val net = async { safely { source.network() } }
        val high = withTimeoutOrNull(remaining()) { safely { source.highAccuracy() } }
        val fix = high?.toFix() ?: fallback(last, net, remaining)
        last.cancel()
        net.cancel()
        fix
    }

    private suspend fun fallback(last: Deferred<Reading?>, net: Deferred<Reading?>, remaining: () -> Long): Fix? {
        val known = last.valueBy(remaining)
        if (known != null && clock.nowMs() - known.timeMs <= MAX_LAST_KNOWN_AGE_MS) return known.toFix()
        return net.valueBy(remaining)?.toFix(prov = "network")
    }

    private fun sampleNow(): Sample {
        val battery = device.battery()
        val network = device.network()
        val signal = network.signal?.takeIf { network.type != Network.NONE && it in -150..0 }
        return Sample(
            ts = clock.nowMs(),
            battery = battery.copy(level = battery.level.coerceIn(0, 100)),
            network = network.copy(signal = signal),
        )
    }

    companion object {
        const val TIME_LIMIT_MS = 30_000L
        const val MAX_LAST_KNOWN_AGE_MS = 120_000L
    }
}

/** The block's value, or null on any failure except cancellation (which a timeout relies on). */
private suspend fun safely(block: suspend () -> Reading?): Reading? = try {
    block()
} catch (e: CancellationException) {
    throw e
} catch (e: Exception) {
    null
}

/** The value once completed, or awaited until [remaining] runs out. */
private suspend fun Deferred<Reading?>.valueBy(remaining: () -> Long): Reading? =
    if (isCompleted) await() else withTimeoutOrNull(remaining()) { await() }
