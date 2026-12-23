package com.jorge.locator.contacts

import okhttp3.HttpUrl
import okhttp3.OkHttpClient

/** `GET {api}/policies/{device}/call` and `POST {api}/contacts/{device}/sync`. Blocking. */
@Suppress("UNUSED_PARAMETER", "unused")
class ContactsHttp(private val http: OkHttpClient) {
    /** The policy's default region; null when not obtained. */
    fun fetchRegion(api: HttpUrl, deviceId: String): String? = null

    /** True only when the server answers 200. */
    fun send(api: HttpUrl, deviceId: String, body: String): Boolean = false
}
