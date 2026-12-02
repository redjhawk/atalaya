package com.jorge.locator.enrolment

import java.security.PrivateKey
import java.security.PublicKey
import java.security.cert.X509Certificate

/** The device's client key. Its private half never leaves the key store; the locator only asks it to sign. */
interface DeviceKey {
    fun exists(): Boolean

    /** Creates a new key, replacing any previous one. */
    fun generate()

    fun publicKey(): PublicKey

    /** SHA256withECDSA signature of [data], DER encoded. */
    fun sign(data: ByteArray): ByteArray

    /** Attaches the signed client certificate to the key, for the TLS client authentication (#29). */
    fun attach(certificate: X509Certificate)

    /** A handle to the private key for the TLS stack to sign with; it is not the key material. */
    fun privateKey(): PrivateKey

    fun delete()
}
