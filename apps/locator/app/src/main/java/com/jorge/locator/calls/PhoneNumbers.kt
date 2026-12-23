package com.jorge.locator.calls

/** National numbering of a region: calling code, national length and the trunk prefix, if any. */
private data class Numbering(val callingCode: String, val nationalLength: Int, val trunk: String?)

private val NUMBERING = mapOf(
    "ES" to Numbering("34", 9, null),
    "FR" to Numbering("33", 9, "0"),
    "PT" to Numbering("351", 9, null),
    "GB" to Numbering("44", 10, "0"),
    "US" to Numbering("1", 10, "1"),
    "CA" to Numbering("1", 10, "1"),
)

private const val SEPARATORS = " -.()/"
private val E164 = Regex("\\+[1-9][0-9]{1,14}")

/** [raw] as an E.164 number, national numbers read in [region]; null when it cannot be normalized. */
fun normalizeE164(raw: String?, region: String): String? {
    if (raw.isNullOrBlank()) return null
    val text = if (raw.startsWith("tel:", ignoreCase = true)) raw.substring(4) else raw
    val plus = text.startsWith("+")
    val digits = StringBuilder()
    for (c in if (plus) text.substring(1) else text) {
        when {
            c in '0'..'9' -> digits.append(c)
            c in SEPARATORS -> Unit
            else -> return null
        }
    }
    val candidate = when {
        plus -> "+$digits"
        digits.startsWith("00") -> "+" + digits.substring(2)
        else -> national(digits.toString(), region) ?: return null
    }
    return candidate.takeIf { isE164(it) }
}

private fun national(digits: String, region: String): String? {
    val numbering = NUMBERING[region] ?: return null
    val trunk = numbering.trunk
    val rest = if (trunk != null && digits.startsWith(trunk) && digits.length - trunk.length == numbering.nationalLength) {
        digits.substring(trunk.length)
    } else {
        digits
    }
    if (rest.length != numbering.nationalLength) return null
    return "+${numbering.callingCode}$rest"
}

fun isE164(text: String): Boolean = E164.matches(text)
