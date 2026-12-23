package com.jorge.locator.contacts

import com.google.i18n.phonenumbers.NumberParseException
import com.google.i18n.phonenumbers.PhoneNumberUtil

private val E164 = Regex("^\\+[1-9][0-9]{1,14}$")
private const val FALLBACK_REGION = "ES"

/** [raw] as an E.164 number, national numbers read in [region]; null when it cannot be normalised. */
fun normalizeE164(raw: String, region: String): String? {
    val util = PhoneNumberUtil.getInstance()
    val known = if (region in util.supportedRegions) region else FALLBACK_REGION
    val parsed = try {
        util.parse(raw, known)
    } catch (e: NumberParseException) {
        return null
    }
    if (!util.isPossibleNumber(parsed)) return null
    return util.format(parsed, PhoneNumberUtil.PhoneNumberFormat.E164).takeIf { E164.matches(it) }
}
