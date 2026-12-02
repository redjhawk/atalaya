package com.jorge.locator.enrolment

import com.jorge.locator.location.Clock
import com.jorge.locator.queue.writeAtomically
import okhttp3.HttpUrl
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import java.io.ByteArrayInputStream
import java.io.File
import java.net.URI
import java.security.MessageDigest
import java.security.cert.CertificateException
import java.security.cert.CertificateFactory
import java.security.cert.X509Certificate
import java.util.Base64

/** What the status screen shows about the enrolment. */
sealed interface EnrolmentState {
    /** No key yet. */
    data object NotStarted : EnrolmentState

    /** Key generated and CSR exported; the signed certificate is still missing. */
    data object AwaitingCertificate : EnrolmentState

    data class Complete(val fingerprint: String, val notAfterMs: Long) : EnrolmentState
}

/** The result of an enrolment action, as the operator reads it from `am broadcast`. */
sealed interface EnrolmentResult {
    val message: String

    data class Done(override val message: String) : EnrolmentResult

    data class Refused(override val message: String) : EnrolmentResult
}

/**
 * Manual, on-site enrolment of the device (ADR 0003, #28): the operator, over `adb`, provisions the device API
 * address, has the key generated and the CSR exported, and imports the certificate signed by the Cloudflare client CA.
 * Everything lives in `dir`, the app's private storage; nothing is written in the code or the repository.
 */
class Enrolment(
    private val dir: File,
    private val key: DeviceKey,
    private val deviceId: () -> String,
    private val clock: Clock,
) {
    private val csrFile get() = File(dir, CSR_FILE)
    private val certificateFile get() = File(dir, CERTIFICATE_FILE)
    private val apiFile get() = File(dir, API_FILE)

    /**
     * Generates the key and writes the CSR. With an existing key and no [replace], the key is kept and the CSR is
     * written again for it: repeating the step never invalidates an enrolled certificate by accident.
     */
    @Synchronized
    fun generateKey(replace: Boolean): EnrolmentResult {
        val existed = key.exists()
        if (!existed || replace) {
            key.generate()
            certificateFile.delete()
        }
        val id = deviceId()
        val csr = pem("CERTIFICATE REQUEST", certificationRequest(key, id))
        dir.mkdirs()
        writeAtomically(csrFile, csr)
        val what = when {
            !existed -> "Clave generada"
            replace -> "Clave sustituida; el certificado anterior ya no vale"
            else -> "La clave ya existía y se conserva"
        }
        return EnrolmentResult.Done("$what. Device: $id. CSR en ${csrFile.path}\n$csr")
    }

    /**
     * Imports the signed certificate, as PEM or base64 (of the PEM or of the DER). It must certify this device's key
     * and be valid now.
     */
    @Synchronized
    fun importCertificate(text: String): EnrolmentResult {
        if (!key.exists()) return EnrolmentResult.Refused("No hay clave: genera primero la clave y el CSR.")
        val certificate = parseCertificate(text)
            ?: return EnrolmentResult.Refused("No es un certificado X.509 en PEM ni en base64.")
        if (!certificate.publicKey.encoded.contentEquals(key.publicKey().encoded)) {
            return EnrolmentResult.Refused("El certificado no corresponde a la clave de este device.")
        }
        val now = clock.nowMs()
        if (now < certificate.notBefore.time || now > certificate.notAfter.time) {
            return EnrolmentResult.Refused("El certificado no está vigente ahora.")
        }
        key.attach(certificate)
        dir.mkdirs()
        writeAtomically(certificateFile, pem("CERTIFICATE", certificate.encoded))
        val fingerprint = fingerprint(certificate)
        return EnrolmentResult.Done(
            "Certificado importado. Alta en el server: atalaya-server device add ${deviceId()} \"<nombre>\" $fingerprint",
        )
    }

    /** Stores the device API address: `https://<host>[:port]`, nothing else. */
    @Synchronized
    fun provisionApi(url: String): EnrolmentResult {
        val api = parseApi(url.trim())
            ?: return EnrolmentResult.Refused("La dirección del device API debe ser https://<host>[:puerto], sin ruta.")
        dir.mkdirs()
        writeAtomically(apiFile, api)
        return EnrolmentResult.Done("Device API: $api")
    }

    /** The provisioned device API address, or null. */
    fun api(): String? = apiFile.takeIf { it.exists() }?.readText()?.takeIf { it.isNotBlank() }

    fun state(): EnrolmentState {
        if (!key.exists()) return EnrolmentState.NotStarted
        val certificate = certificateFile.takeIf { it.exists() }?.readText()?.let(::parseCertificate)
            ?: return EnrolmentState.AwaitingCertificate
        return EnrolmentState.Complete(fingerprint(certificate), certificate.notAfter.time)
    }

    /**
     * The key and certificate the TLS client presents, or null until enrolment is complete. The certificate must still
     * certify the current key, so a replaced key never presents the old certificate.
     */
    fun tlsIdentity(): TlsIdentity? {
        if (!key.exists()) return null
        val certificate = certificateFile.takeIf { it.exists() }?.readText()?.let(::parseCertificate) ?: return null
        if (!certificate.publicKey.encoded.contentEquals(key.publicKey().encoded)) return null
        return TlsIdentity(key.privateKey(), listOf(certificate))
    }

    /** The device API to send to: only once enrolment is complete and an address is provisioned. */
    fun sendingApi(): HttpUrl? {
        if (state() !is EnrolmentState.Complete) return null
        return api()?.toHttpUrlOrNull()
    }

    companion object {
        const val CSR_FILE = "device.csr"
        const val CERTIFICATE_FILE = "device.crt"
        const val API_FILE = "device-api"

        fun fingerprint(certificate: X509Certificate): String =
            MessageDigest.getInstance("SHA-256").digest(certificate.encoded).joinToString("") { "%02x".format(it) }
    }
}

private val PEM_ARMOUR = Regex("-----(BEGIN|END) [A-Z ]+-----")

internal fun parseCertificate(text: String): X509Certificate? {
    val der = decodeCertificateText(text) ?: return null
    return try {
        CertificateFactory.getInstance("X.509").generateCertificate(ByteArrayInputStream(der)) as? X509Certificate
    } catch (e: CertificateException) {
        null
    }
}

private fun decodeCertificateText(text: String): ByteArray? {
    fun base64(value: String): ByteArray? = try {
        Base64.getDecoder().decode(value.filterNot { it.isWhitespace() })
    } catch (e: IllegalArgumentException) {
        null
    }
    if (PEM_ARMOUR.containsMatchIn(text)) return base64(PEM_ARMOUR.replace(text, ""))
    val decoded = base64(text) ?: return null
    val asText = decoded.toString(Charsets.US_ASCII)
    return if (PEM_ARMOUR.containsMatchIn(asText)) base64(PEM_ARMOUR.replace(asText, "")) else decoded
}

private fun parseApi(url: String): String? {
    val uri = try {
        URI(url)
    } catch (e: java.net.URISyntaxException) {
        return null
    }
    if (uri.scheme != "https" || uri.host.isNullOrEmpty()) return null
    if (uri.userInfo != null || uri.query != null || uri.fragment != null) return null
    if (!uri.path.isNullOrEmpty() && uri.path != "/") return null
    val port = if (uri.port == -1) "" else ":${uri.port}"
    return "https://${uri.host.lowercase()}$port"
}
