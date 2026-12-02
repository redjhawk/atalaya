package com.jorge.locator.enrolment

import java.security.KeyPair
import java.security.KeyPairGenerator
import java.security.PrivateKey
import java.security.PublicKey
import java.security.Signature
import java.security.cert.X509Certificate
import java.security.spec.ECGenParameterSpec

// Test-only fixtures: two throwaway self-signed certificates made with openssl for these tests. Their private keys were
// discarded; they certify nothing real and are never used outside the JVM tests.

/** Self-signed, CN=test-device; valid until TEST_CERTIFICATE_NOT_AFTER_MS. */
const val TEST_CERTIFICATE_BASE64 = "MIIBbjCCARSgAwIBAgIBATAKBggqhkjOPQQDAjAWMRQwEgYDVQQDDAt0ZXN0LWRldmljZTAeFw0yNjEyMDIwNzMwNTNaFw0zNjExMjkwNzMwNTNaMBYxFDASBgNVBAMMC3Rlc3QtZGV2aWNlMFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAE+6IbifnmgG9N0gEfyGKhyZ5Vyw1g3EjwomyU5833oScBr4X2IBWZB0tdFNhX+WK4VHzBt7fz5LYS4aF8J6u/yqNTMFEwHQYDVR0OBBYEFEY6dLp1Z+OPBIm534drn36OzxQvMB8GA1UdIwQYMBaAFEY6dLp1Z+OPBIm534drn36OzxQvMA8GA1UdEwEB/wQFMAMBAf8wCgYIKoZIzj0EAwIDSAAwRQIgF77uVcpkdjB6ulfBxwbLvghDbeyLeA8F5VrnkZ7vO48CIQDJgV2xP+P7Uxe9OU8UvFW/D6S1JjPEnIgEH0GzSj7NOg=="
const val TEST_CERTIFICATE_NOT_AFTER_MS = 2111556653000L
const val TEST_CERTIFICATE_FINGERPRINT = "b123ad0f31daead14fccdf13b715e4fc8745ceda9cebd4a655175d48eb85e656"

/** Self-signed, CN=other-device, for another key. */
const val OTHER_CERTIFICATE_BASE64 = "MIIBcDCCARagAwIBAgIBAjAKBggqhkjOPQQDAjAXMRUwEwYDVQQDDAxvdGhlci1kZXZpY2UwHhcNMjYxMjAyMDczMDUzWhcNMzYxMTI5MDczMDUzWjAXMRUwEwYDVQQDDAxvdGhlci1kZXZpY2UwWTATBgcqhkjOPQIBBggqhkjOPQMBBwNCAASQlROEzk9AWzCuOzTQFVSpOC3aUiB8EaWZx8V495aN4m7TR0jmPeMMhn3+wbxXJV6Soc+GYn69ifhR4czGNKkOo1MwUTAdBgNVHQ4EFgQUMc5ibeYMJt8fipLpEbbEoWfDq3UwHwYDVR0jBBgwFoAUMc5ibeYMJt8fipLpEbbEoWfDq3UwDwYDVR0TAQH/BAUwAwEB/zAKBggqhkjOPQQDAgNIADBFAiBuBMYbUgz0XVQSkbHlFLcBReQvDX3jnRB9pJP+WZAWagIhAI+xVLJIC+P485KZG7jCXd8uelJBokhpA7n7jcg8Yf97"

fun testCertificatePem(base64: String = TEST_CERTIFICATE_BASE64): String =
    "-----BEGIN CERTIFICATE-----\n" + base64.chunked(64).joinToString("\n") + "\n-----END CERTIFICATE-----\n"

/**
 * The public key of TEST_CERTIFICATE with an unrelated private key: enough to import the certificate, whose check is on
 * the public key. A CSR signed by it does not verify, and the tests that check CSRs use a random key instead.
 */
fun testKeyPair(): KeyPair = KeyPair(testCertificate().publicKey, randomKeyPair().private)

fun testCertificate(): X509Certificate = parseCertificate(TEST_CERTIFICATE_BASE64)!!

fun randomKeyPair(): KeyPair =
    KeyPairGenerator.getInstance("EC").apply { initialize(ECGenParameterSpec("secp256r1")) }.generateKeyPair()

/** A software key standing in for Android Keystore: [generate] takes the next of [upcoming], else a random key. */
class FakeDeviceKey(vararg upcoming: KeyPair) : DeviceKey {
    private val queue = ArrayDeque(upcoming.toList())
    var pair: KeyPair? = null
        private set
    var attached: X509Certificate? = null
        private set

    override fun exists() = pair != null

    override fun generate() {
        pair = queue.removeFirstOrNull() ?: randomKeyPair()
        attached = null
    }

    override fun publicKey(): PublicKey = pair!!.public

    override fun sign(data: ByteArray): ByteArray = Signature.getInstance("SHA256withECDSA").run {
        initSign(pair!!.private)
        update(data)
        sign()
    }

    override fun attach(certificate: X509Certificate) {
        check(pair != null)
        attached = certificate
    }

    override fun privateKey(): PrivateKey = pair!!.private

    override fun delete() {
        pair = null
        attached = null
    }
}

/** A minimal DER reader for the tests: one TLV and its raw bytes. */
class Der(val tag: Int, val content: ByteArray, val raw: ByteArray) {
    fun children(): List<Der> {
        val out = mutableListOf<Der>()
        var i = 0
        while (i < content.size) {
            val node = read(content, i)
            out += node
            i += node.raw.size
        }
        return out
    }

    companion object {
        fun read(bytes: ByteArray, at: Int = 0): Der {
            val tag = bytes[at].toInt() and 0xFF
            var i = at + 1
            var length = bytes[i++].toInt() and 0xFF
            if (length and 0x80 != 0) {
                val n = length and 0x7F
                length = 0
                repeat(n) { length = (length shl 8) or (bytes[i++].toInt() and 0xFF) }
            }
            return Der(tag, bytes.copyOfRange(i, i + length), bytes.copyOfRange(at, i + length))
        }
    }
}
