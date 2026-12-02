package com.jorge.locator.enrolment

import com.jorge.locator.FakeClock
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File
import java.security.Signature
import java.util.Base64

class EnrolmentTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private val deviceId = "3f2a5c1e-9b7d-4e2f-8a6c-1d0e9f8b7a65-xcover5"
    private val beforeExpiry = FakeClock(TEST_CERTIFICATE_NOT_AFTER_MS - 86_400_000L)

    private fun enrolment(key: DeviceKey, clock: FakeClock = beforeExpiry, dir: File = tmp.root) =
        Enrolment(dir, key, { deviceId }, clock)

    private fun csrOnDisk(): ByteArray {
        val pem = File(tmp.root, Enrolment.CSR_FILE).readText()
        assertTrue(pem.startsWith("-----BEGIN CERTIFICATE REQUEST-----\n"))
        assertTrue(pem.endsWith("-----END CERTIFICATE REQUEST-----\n"))
        return Base64.getMimeDecoder().decode(pem.lines().filterNot { it.startsWith("-----") }.joinToString(""))
    }

    @Test
    fun `generating the key writes a CSR for this device, signed by its key`() {
        val key = FakeDeviceKey()
        val result = enrolment(key).generateKey(replace = false)

        assertTrue(result is EnrolmentResult.Done)
        assertTrue(result.message.contains(deviceId))
        val (info, algorithm, signature) = Der.read(csrOnDisk()).children()
        val (version, subject, publicKeyInfo) = info.children()
        assertArrayEquals(byteArrayOf(0), version.content)
        assertTrue(subject.raw.toString(Charsets.UTF_8).contains(deviceId))
        assertArrayEquals(key.publicKey().encoded, publicKeyInfo.raw)
        assertEquals("06082a8648ce3d040302", algorithm.content.joinToString("") { "%02x".format(it) })
        val verifies = Signature.getInstance("SHA256withECDSA").run {
            initVerify(key.publicKey())
            update(info.raw)
            verify(signature.content.copyOfRange(1, signature.content.size))
        }
        assertTrue(verifies)
        assertEquals(EnrolmentState.AwaitingCertificate, enrolment(key).state())
    }

    @Test
    fun `generating again keeps the key and an imported certificate`() {
        val key = FakeDeviceKey(testKeyPair())
        val enrolment = enrolment(key)
        enrolment.generateKey(replace = false)
        enrolment.importCertificate(testCertificatePem())
        val before = key.publicKey().encoded

        enrolment.generateKey(replace = false)

        assertArrayEquals(before, key.publicKey().encoded)
        assertEquals(
            EnrolmentState.Complete(TEST_CERTIFICATE_FINGERPRINT, TEST_CERTIFICATE_NOT_AFTER_MS),
            enrolment.state(),
        )
    }

    @Test
    fun `replacing the key drops the certificate`() {
        val key = FakeDeviceKey(testKeyPair())
        val enrolment = enrolment(key)
        enrolment.generateKey(replace = false)
        enrolment.importCertificate(testCertificatePem())

        enrolment.generateKey(replace = true)

        assertFalse(key.publicKey().encoded.contentEquals(testKeyPair().public.encoded))
        assertEquals(EnrolmentState.AwaitingCertificate, enrolment.state())
        assertFalse(File(tmp.root, Enrolment.CERTIFICATE_FILE).exists())
    }

    @Test
    fun `the signed certificate is accepted as PEM, base64 of the PEM or base64 of the DER`() {
        val inputs = listOf(
            testCertificatePem(),
            Base64.getEncoder().encodeToString(testCertificatePem().toByteArray()),
            TEST_CERTIFICATE_BASE64,
        )
        for (input in inputs) {
            val dir = tmp.newFolder()
            val key = FakeDeviceKey(testKeyPair())
            val enrolment = enrolment(key, dir = dir)
            enrolment.generateKey(replace = false)

            val result = enrolment.importCertificate(input)

            assertTrue(input, result is EnrolmentResult.Done)
            assertTrue(result.message.contains("device add $deviceId"))
            assertTrue(result.message.contains(TEST_CERTIFICATE_FINGERPRINT))
            assertEquals(testCertificate(), key.attached)
            assertEquals(
                EnrolmentState.Complete(TEST_CERTIFICATE_FINGERPRINT, TEST_CERTIFICATE_NOT_AFTER_MS),
                enrolment.state(),
            )
        }
    }

    @Test
    fun `a certificate is refused without a key, for another key, out of validity or unreadable`() {
        val noKey = enrolment(FakeDeviceKey())
        assertTrue(noKey.importCertificate(testCertificatePem()) is EnrolmentResult.Refused)

        val key = FakeDeviceKey(testKeyPair())
        val enrolment = enrolment(key)
        enrolment.generateKey(replace = false)
        assertTrue(enrolment.importCertificate(testCertificatePem(OTHER_CERTIFICATE_BASE64)) is EnrolmentResult.Refused)
        assertTrue(enrolment.importCertificate("not a certificate") is EnrolmentResult.Refused)
        val expired = enrolment(key, FakeClock(TEST_CERTIFICATE_NOT_AFTER_MS + 1))
        assertTrue(expired.importCertificate(testCertificatePem()) is EnrolmentResult.Refused)

        assertEquals(null, key.attached)
        assertEquals(EnrolmentState.AwaitingCertificate, enrolment.state())
    }

    @Test
    fun `without anything the enrolment has not started and no API is provisioned`() {
        val enrolment = enrolment(FakeDeviceKey())
        assertEquals(EnrolmentState.NotStarted, enrolment.state())
        assertEquals(null, enrolment.api())
    }

    @Test
    fun `the device API address is https with a host and optional port, nothing else`() {
        val enrolment = enrolment(FakeDeviceKey())

        assertTrue(enrolment.provisionApi(" https://API.Example.invalid ") is EnrolmentResult.Done)
        assertEquals("https://api.example.invalid", enrolment.api())
        assertTrue(enrolment.provisionApi("https://api.example.invalid:8443/") is EnrolmentResult.Done)
        assertEquals("https://api.example.invalid:8443", enrolment.api())

        val refused = listOf(
            "http://api.example.invalid",
            "https://api.example.invalid/telemetry",
            "https://user@api.example.invalid",
            "https://api.example.invalid?x=1",
            "api.example.invalid",
            "",
        )
        for (url in refused) {
            assertTrue(url, enrolment.provisionApi(url) is EnrolmentResult.Refused)
        }
        assertEquals("https://api.example.invalid:8443", enrolment.api())
    }
}
