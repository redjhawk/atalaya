package com.jorge.locator.calls

import okhttp3.HttpUrl
import okhttp3.OkHttpClient

/** `GET {api}/policies/{device id}/call`; null on any failure. Blocking. */
class CallPolicyHttp(private val http: OkHttpClient) {
    fun fetch(api: HttpUrl, deviceId: String): CallPolicy? = TODO("not implemented")
}
