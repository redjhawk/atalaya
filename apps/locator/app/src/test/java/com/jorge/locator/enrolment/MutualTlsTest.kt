package com.jorge.locator.enrolment

import com.jorge.locator.FakeClock
import com.jorge.locator.queue.Batch
import com.jorge.locator.queue.QueuedFix
import com.jorge.locator.queue.SendResult
import com.jorge.locator.queue.TelemetryClient
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import okhttp3.tls.HandshakeCertificates
import okhttp3.tls.HeldCertificate
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.security.KeyPair
import java.util.concurrent.TimeUnit

/**
 * The device API seen through a local TLS server that, like the edge in front of the real one (ADR 0003), requires a
 * client certificate signed by its client CA.
 */
class MutualTlsTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private val deviceId = "3f2a5c1e-9b7d-4e2f-8a6c-1d0e9f8b7a65-xcover5"
    private val clock = FakeClock(System.currentTimeMillis())

    private val serverCa = HeldCertificate.Builder().certificateAuthority(0).ecdsa256().build()
    private val serverCertificate = HeldCertificate.Builder().addSubjectAlternativeName("localhost")
        .signedBy(serverCa).ecdsa256().build()
    private val clientCa = HeldCertificate.Builder().certificateAuthority(0).ecdsa256().build()
    private val deviceCertificate = HeldCertificate.Builder().commonName(deviceId).signedBy(clientCa).ecdsa256().build()

    private val server = MockWebServer()

    @Before
    fun startServer() {
        val handshake = HandshakeCertificates.Builder()
            .heldCertificate(serverCertificate, serverCa.certificate)
            .addTrustedCertificate(clientCa.certificate)
            .build()
        server.useHttps(handshake.sslSocketFactory(), false)
        server.requireClientAuth()
        server.start()
    }

    @After
    fun stopServer() = server.shutdown()

    private fun api() = okhttp3.HttpUrl.Builder().scheme("https").host("localhost").port(server.port).build()

    private val trustServer = HandshakeCertificates.Builder().addTrustedCertificate(serverCa.certificate).build()

    private fun enrolment(key: DeviceKey) = Enrolment(tmp.root, key, { deviceId }, clock)

    private fun client(enrolment: Enrolment) =
        TelemetryClient(mutualTlsHttp(enrolment::tlsIdentity, trustServer.trustManager))

    private val batch = Batch(listOf(QueuedFix("f1", 40.4, -3.7, 12.0, clock.nowMs, "gps")), emptyList())

    private fun enrolled(): Enrolment {
        val enrolment = enrolment(FakeDeviceKey(KeyPair(deviceCertificate.keyPair.public, deviceCertificate.keyPair.private)))
        enrolment.generateKey(replace = false)
        assertTrue(enrolment.importCertificate(deviceCertificate.certificatePem()) is EnrolmentResult.Done)
        enrolment.provisionApi(api().toString())
        return enrolment
    }

    @Test
    fun `an enrolled device presents its client certificate and no other credential`() {
        server.enqueue(MockResponse().setBody("""{"fixes":["f1"]}"""))
        val enrolment = enrolled()

        val result = client(enrolment).send(enrolment.sendingApi()!!, deviceId, batch)

        assertEquals(SendResult.Confirmed(com.jorge.locator.queue.Confirmation(fixes = listOf("f1"))), result)
        val request = server.takeRequest(5, TimeUnit.SECONDS)!!
        assertEquals("/telemetry/$deviceId", request.path)
        assertEquals(deviceCertificate.certificate, request.handshake!!.peerCertificates.single())
        assertNull(request.getHeader("Authorization"))
        assertNull(request.getHeader("Cookie"))
    }

    @Test
    fun `without the certificate the handshake is refused and nothing reaches the server`() {
        val enrolment = enrolment(FakeDeviceKey(KeyPair(deviceCertificate.keyPair.public, deviceCertificate.keyPair.private)))
        enrolment.generateKey(replace = false)
        enrolment.provisionApi(api().toString())
        assertNull(enrolment.tlsIdentity())

        val result = client(enrolment).send(api(), deviceId, batch)

        assertEquals(SendResult.Failed, result)
        assertEquals(0, server.requestCount)
    }

    @Test
    fun `nothing is sent until enrolment is complete and an address is provisioned`() {
        val enrolment = enrolment(FakeDeviceKey(KeyPair(deviceCertificate.keyPair.public, deviceCertificate.keyPair.private)))
        assertNull(enrolment.sendingApi())
        enrolment.provisionApi(api().toString())
        assertNull(enrolment.sendingApi())
        enrolment.generateKey(replace = false)
        assertNull(enrolment.sendingApi())
        enrolment.importCertificate(deviceCertificate.certificatePem())
        assertEquals(api(), enrolment.sendingApi())
    }

    @Test
    fun `a replaced key no longer presents the old certificate`() {
        val enrolment = enrolled()
        enrolment.generateKey(replace = true)

        assertNull(enrolment.tlsIdentity())
        assertNull(enrolment.sendingApi())
    }
}
