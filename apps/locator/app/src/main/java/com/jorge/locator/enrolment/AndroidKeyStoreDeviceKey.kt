package com.jorge.locator.enrolment

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import java.security.KeyPairGenerator
import java.security.KeyStore
import java.security.PrivateKey
import java.security.PublicKey
import java.security.Signature
import java.security.cert.X509Certificate
import java.security.spec.ECGenParameterSpec

/**
 * An EC P-256 key in Android Keystore: generated inside it, non-exportable, usable only to sign (ADR 0003). On the
 * reference device the key lives in the TEE (#10).
 */
class AndroidKeyStoreDeviceKey(private val alias: String = ALIAS) : DeviceKey {
    private val store: KeyStore get() = KeyStore.getInstance(PROVIDER).apply { load(null) }

    override fun exists(): Boolean = store.containsAlias(alias)

    override fun generate() {
        delete()
        val spec = KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_SIGN)
            .setAlgorithmParameterSpec(ECGenParameterSpec("secp256r1"))
            // TLS signs with the digest of its handshake; NONE lets the TLS stack use the key directly.
            .setDigests(
                KeyProperties.DIGEST_NONE,
                KeyProperties.DIGEST_SHA256,
                KeyProperties.DIGEST_SHA384,
                KeyProperties.DIGEST_SHA512,
            )
            .setUserAuthenticationRequired(false)
            .build()
        KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_EC, PROVIDER).apply { initialize(spec) }.generateKeyPair()
    }

    override fun publicKey(): PublicKey = store.getCertificate(alias)?.publicKey ?: error("no device key")

    override fun sign(data: ByteArray): ByteArray = Signature.getInstance("SHA256withECDSA").run {
        initSign(privateKey())
        update(data)
        sign()
    }

    override fun attach(certificate: X509Certificate) {
        store.setKeyEntry(alias, privateKey(), null, arrayOf(certificate))
    }

    override fun delete() {
        val store = store
        if (store.containsAlias(alias)) store.deleteEntry(alias)
    }

    override fun privateKey(): PrivateKey = store.getKey(alias, null) as? PrivateKey ?: error("no device key")

    companion object {
        const val PROVIDER = "AndroidKeyStore"
        const val ALIAS = "atalaya-device"
    }
}
