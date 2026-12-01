package com.jorge.locator.location

data class Report(val fix: Fix?, val sample: Sample)

data class Sample(val ts: Long, val battery: Battery, val network: Network)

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
