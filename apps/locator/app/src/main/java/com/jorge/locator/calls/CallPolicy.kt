package com.jorge.locator.calls

import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray

/** The three modes of the call policy (FR-CALLPOLICY). */
enum class CallMode { OFF, ALL_CONTACTS, EXPLICIT_LIST }

/** The call policy of this device: its mode, the allowed E.164 numbers and the region of national numbers. */
data class CallPolicy(val mode: CallMode, val allowedNumbers: List<String>, val defaultRegion: String) {
    val restricted: Boolean
        get() = mode != CallMode.OFF

    companion object {
        val DEFAULT = CallPolicy(CallMode.OFF, emptyList(), "ES")
    }
}

private const val MAX_NUMBERS = 1000
private val REGION = Regex("[A-Z]{2}")

/** The policy in [text]; null when it is not the FR-CALLPOLICY shape. */
fun parseCallPolicy(text: String): CallPolicy? {
    val root = try {
        Json.parseToJsonElement(text)
    } catch (e: SerializationException) {
        return null
    } catch (e: IllegalArgumentException) {
        return null
    }
    val obj = root as? JsonObject ?: return null
    val mode = obj.string("mode")?.let { name -> CallMode.entries.firstOrNull { it.name == name } } ?: return null
    val array = obj["allowed_numbers"] as? JsonArray ?: return null
    if (array.size > MAX_NUMBERS) return null
    val numbers = array.map { element ->
        val number = (element as? JsonPrimitive)?.takeIf { it.isString }?.content
        if (number == null || !isE164(number)) return null
        number
    }
    val region = obj.string("default_region")?.takeIf { REGION.matches(it) } ?: return null
    return CallPolicy(mode, numbers, region)
}

private fun JsonObject.string(key: String): String? =
    (get(key) as? JsonPrimitive)?.takeIf { it.isString }?.content

fun encodeCallPolicy(policy: CallPolicy): String =
    buildJsonObject {
        put("mode", policy.mode.name)
        putJsonArray("allowed_numbers") { policy.allowedNumbers.forEach { add(JsonPrimitive(it)) } }
        put("default_region", policy.defaultRegion)
    }.toString()
