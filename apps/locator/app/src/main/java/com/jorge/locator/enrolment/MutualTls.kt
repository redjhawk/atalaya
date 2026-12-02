package com.jorge.locator.enrolment

import okhttp3.OkHttpClient
import java.net.Socket
import java.security.KeyStore
import java.security.Principal
import java.security.PrivateKey
import java.security.cert.X509Certificate
import java.util.concurrent.TimeUnit
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLEngine
import javax.net.ssl.TrustManagerFactory
import javax.net.ssl.X509ExtendedKeyManager
import javax.net.ssl.X509TrustManager

/** What the TLS client presents: the Keystore key and the certificate imported at enrolment (ADR 0003). */
class TlsIdentity(val key: PrivateKey, val chain: List<X509Certificate>)

/**
 * Offers the device's client certificate in every TLS handshake. [identity] is read at each handshake, so a
 * certificate imported or a key replaced while the app runs applies to the next connection; with no identity the
 * handshake goes on without a certificate and the device API refuses it.
 */
class DeviceKeyManager(private val identity: () -> TlsIdentity?) : X509ExtendedKeyManager() {
    private fun alias(keyTypes: Array<out String>?): String? {
        val current = identity() ?: return null
        val type = current.key.algorithm
        return ALIAS.takeIf { keyTypes == null || keyTypes.any { it.equals(type, ignoreCase = true) } }
    }

    override fun chooseClientAlias(keyType: Array<out String>?, issuers: Array<out Principal>?, socket: Socket?) =
        alias(keyType)

    override fun chooseEngineClientAlias(keyType: Array<out String>?, issuers: Array<out Principal>?, engine: SSLEngine?) =
        alias(keyType)

    override fun getClientAliases(keyType: String?, issuers: Array<out Principal>?): Array<String>? =
        alias(keyType?.let { arrayOf(it) })?.let { arrayOf(it) }

    override fun getCertificateChain(alias: String?): Array<X509Certificate>? =
        if (alias == ALIAS) identity()?.chain?.toTypedArray() else null

    override fun getPrivateKey(alias: String?): PrivateKey? = if (alias == ALIAS) identity()?.key else null

    // The device is only ever a client.
    override fun getServerAliases(keyType: String?, issuers: Array<out Principal>?): Array<String>? = null

    override fun chooseServerAlias(keyType: String?, issuers: Array<out Principal>?, socket: Socket?): String? = null

    private companion object {
        const val ALIAS = "atalaya-device"
    }
}

/**
 * The HTTP client of the device API: TLS with the device's client certificate and no other credential. [trust] is the
 * system's CAs unless a test passes its own.
 */
fun mutualTlsHttp(identity: () -> TlsIdentity?, trust: X509TrustManager = systemTrust()): OkHttpClient {
    val context = SSLContext.getInstance("TLS").apply {
        init(arrayOf(DeviceKeyManager(identity)), arrayOf(trust), null)
    }
    return OkHttpClient.Builder()
        .sslSocketFactory(context.socketFactory, trust)
        .connectTimeout(15, TimeUnit.SECONDS)
        .readTimeout(30, TimeUnit.SECONDS)
        .writeTimeout(30, TimeUnit.SECONDS)
        .callTimeout(60, TimeUnit.SECONDS)
        .build()
}

private fun systemTrust(): X509TrustManager =
    TrustManagerFactory.getInstance(TrustManagerFactory.getDefaultAlgorithm()).run {
        init(null as KeyStore?)
        trustManagers.filterIsInstance<X509TrustManager>().first()
    }
