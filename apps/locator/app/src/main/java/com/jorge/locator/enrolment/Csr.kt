package com.jorge.locator.enrolment

import java.io.ByteArrayOutputStream
import java.util.Base64

/**
 * A PKCS#10 certificate signing request (RFC 2986) for [key], with subject `CN=<commonName>` and no attributes,
 * signed with ecdsa-with-SHA256. Built by hand: the key store signs, nothing else touches the private key.
 */
fun certificationRequest(key: DeviceKey, commonName: String): ByteArray {
    val subject = sequence(set(sequence(oid(OID_COMMON_NAME), utf8(commonName))))
    val info = sequence(integer(0), subject, key.publicKey().encoded, tagged(0, ByteArray(0)))
    val algorithm = sequence(oid(OID_ECDSA_WITH_SHA256))
    return sequence(info, algorithm, bitString(key.sign(info)))
}

fun pem(type: String, der: ByteArray): String {
    val body = Base64.getMimeEncoder(64, "\n".toByteArray()).encodeToString(der)
    return "-----BEGIN $type-----\n$body\n-----END $type-----\n"
}

private const val OID_COMMON_NAME = "2.5.4.3"
private const val OID_ECDSA_WITH_SHA256 = "1.2.840.10045.4.3.2"

private fun tlv(tag: Int, content: ByteArray): ByteArray = ByteArrayOutputStream().apply {
    write(tag)
    write(length(content.size))
    write(content)
}.toByteArray()

private fun length(n: Int): ByteArray = when {
    n < 0x80 -> byteArrayOf(n.toByte())
    n < 0x100 -> byteArrayOf(0x81.toByte(), n.toByte())
    else -> byteArrayOf(0x82.toByte(), (n shr 8).toByte(), n.toByte())
}

private fun concat(parts: Array<out ByteArray>): ByteArray =
    ByteArrayOutputStream().apply { parts.forEach { write(it) } }.toByteArray()

private fun sequence(vararg parts: ByteArray) = tlv(0x30, concat(parts))

private fun set(vararg parts: ByteArray) = tlv(0x31, concat(parts))

private fun tagged(number: Int, content: ByteArray) = tlv(0xA0 or number, content)

private fun integer(value: Int) = tlv(0x02, byteArrayOf(value.toByte()))

private fun utf8(value: String) = tlv(0x0C, value.toByteArray(Charsets.UTF_8))

private fun bitString(value: ByteArray) = tlv(0x03, byteArrayOf(0) + value)

private fun oid(dotted: String): ByteArray {
    val arcs = dotted.split('.').map { it.toLong() }
    val out = ByteArrayOutputStream()
    out.write((arcs[0] * 40 + arcs[1]).toInt())
    for (arc in arcs.drop(2)) {
        val chunks = mutableListOf((arc and 0x7F).toInt())
        var rest = arc shr 7
        while (rest > 0) {
            chunks.add(0, ((rest and 0x7F) or 0x80).toInt())
            rest = rest shr 7
        }
        chunks.forEach { out.write(it) }
    }
    return tlv(0x06, out.toByteArray())
}
