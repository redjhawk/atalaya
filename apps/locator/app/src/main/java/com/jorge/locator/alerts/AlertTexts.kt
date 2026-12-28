package com.jorge.locator.alerts

import com.jorge.locator.location.Fix
import java.time.ZoneId

/** The SMS text of an alert (FR-ANTIALERT-045, 046). */
object AlertTexts {
    fun sms(type: String, atMs: Long, endsAtMs: Long?, device: String, zone: ZoneId, fix: Fix?, nowMs: Long): String = ""
}
