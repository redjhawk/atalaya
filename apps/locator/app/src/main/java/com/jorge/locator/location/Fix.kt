package com.jorge.locator.location

import kotlinx.serialization.Serializable

@Serializable
data class Fix(val lat: Double, val lon: Double, val acc: Double, val ts: Long, val prov: String)

// TODO(issue #26): stub, implementation pending.
fun Reading.toFix(prov: String = this.prov): Fix = Fix(lat = 0.0, lon = 0.0, acc = 0.0, ts = 0L, prov = "")
