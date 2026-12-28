package com.jorge.locator.alerts

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/** One alert number, in call order (contract anti-theft-alerts 1). */
data class AlertNumber(val name: String, val number: String)

/** An event, identified by `(activation_id, type, at)`; [type] is `ACTIVATED`, `RENEWED`, `DEACTIVATED` or `EXPIRED`. */
data class AlertEvent(val activationId: Long, val type: String, val at: Long)

/** A `200` answer of `GET /anti-theft-alerts/{device}`. */
data class AlertQuery(
    val deviceName: String,
    val activationId: Long?,
    val active: Boolean,
    val endsAt: Long?,
    val numbers: List<AlertNumber>,
    val pending: List<AlertEvent>,
)

/** A status object of a result: exactly `status`, `at`, `reason`. */
@Serializable
data class StatusBody(val status: String, val at: Long?, val reason: String?)

/** One element of `results`, with at least one of [sms] and [call]. */
@Serializable
data class ResultEntry(val name: String, val number: String, val sms: StatusBody? = null, val call: StatusBody? = null)

/** The body of `POST /anti-theft-alerts/{device}/results`. */
@Serializable
data class ResultBody(
    @SerialName("activation_id") val activationId: Long,
    val type: String,
    val at: Long,
    val results: List<ResultEntry>,
)

/** How the locator treats the answer to a result (contract anti-theft-alerts 2). */
enum class PostOutcome { STORED, NOT_REGISTERED, REJECTED, RETRY }

/** Why an SMS or a call could not be made; [wire] is the contract's `reason`. */
enum class Reason(val wire: String) {
    NO_SERVICE("no_service"),
    RADIO_OFF("radio_off"),
    NO_PERMISSION("no_permission"),
    ERROR("error"),
}

/** The device API of the alerts, bound to the enrolled device. Blocking. */
interface AlertsApi {
    /** Route 1; null when the answer is not a valid `200`. */
    fun fetch(): AlertQuery?

    /** Route 2. */
    fun post(body: ResultBody): PostOutcome
}
