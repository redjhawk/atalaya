package com.jorge.locator.queue

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

// The stored and sent forms of queued elements (batch contract of #13).

@Serializable
data class QueuedFix(val id: String, val lat: Double, val lon: Double, val acc: Double, val ts: Long, val prov: String)

@Serializable
data class QueuedSample(
    val id: String,
    val ts: Long,
    val battery: WireBattery,
    val network: WireNetwork,
    val tracking: WireTracking? = null,
)

@Serializable
data class WireTracking(val state: String, val since: Long? = null)

@Serializable
data class WireBattery(val level: Int, val charging: Boolean)

@Serializable
data class WireNetwork(val type: String, val signal: Int? = null)

@Serializable
data class Batch(val fixes: List<QueuedFix>, val samples: List<QueuedSample>)

@Serializable
data class Confirmation(val fixes: List<String> = emptyList(), val samples: List<String> = emptyList())

internal val WireJson = Json {
    explicitNulls = false
    ignoreUnknownKeys = true
}
