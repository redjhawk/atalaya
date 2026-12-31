package com.jorge.locator.location

data class Report(val fix: Fix?, val sample: Sample)

data class Sample(val ts: Long, val battery: Battery, val network: Network, val tracking: TrackingState? = null)

/** The tracking state put in a sample; build it with `trackingStateOf`. [since] only with [STILL]. */
data class TrackingState(val state: String, val since: Long? = null) {
    companion object {
        const val MOVING = "moving"
        const val STILL = "still"
        const val REDUCED = "reduced"
        const val NO_PERMISSION = "no_permission"
        const val ANTI_THEFT = "anti_theft"
    }
}

data class Battery(val level: Int, val charging: Boolean)

data class Network(val type: String, val signal: Int? = null) {
    companion object {
        const val WIFI = "wifi"
        const val MOBILE = "mobile"
        const val NONE = "none"
    }
}

interface DeviceState {
    fun battery(): Battery

    fun network(): Network
}

/** A sample of the battery and network now, clamped as the batch rules ask, with [tracking]. */
fun DeviceState.sampleAt(ts: Long, tracking: TrackingState?): Sample {
    val battery = battery()
    val network = network()
    val signal = network.signal?.takeIf { network.type != Network.NONE && it in -150..0 }
    return Sample(
        ts = ts,
        battery = battery.copy(level = battery.level.coerceIn(0, 100)),
        network = network.copy(signal = signal),
        tracking = tracking,
    )
}
