package com.jorge.locator.calls

import com.google.i18n.phonenumbers.PhoneNumberUtil
import com.google.i18n.phonenumbers.PhoneNumberUtil.PhoneNumberFormat
import com.google.i18n.phonenumbers.PhoneNumberUtil.ValidationResult

private const val SEPARATORS = " -.()/"
private val E164 = Regex("\\+[1-9][0-9]{1,14}")
private val util: PhoneNumberUtil by lazy { PhoneNumberUtil.getInstance() }

/**
 * [raw] as an E.164 number, national numbers read with the numbering plan of [region]; null when it cannot be
 * normalized. International numbers (`+`, `00`) ignore the region. Never throws.
 */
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
    if (digits.isEmpty()) return null
    val candidate = when {
        plus -> parse("+$digits", null)
        digits.startsWith("00") -> parse("+" + digits.substring(2), null)
        region in util.supportedRegions -> parse(digits.toString(), region)
        else -> null
    }
    return candidate?.takeIf { isE164(it) }
}

/** [number] parsed with [region] (null for international input) and formatted E.164 when its length is possible. */
private fun parse(number: String, region: String?): String? = try {
    val parsed = util.parse(number, region)
    if (util.isPossibleNumberWithReason(parsed) == ValidationResult.IS_POSSIBLE) {
        util.format(parsed, PhoneNumberFormat.E164)
    } else {
        null
    }
} catch (e: Exception) {
    null
}

fun isE164(text: String): Boolean = E164.matches(text)
