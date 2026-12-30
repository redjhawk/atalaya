package com.jorge.locator

import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import org.w3c.dom.Element
import java.io.File
import javax.xml.parsers.DocumentBuilderFactory

private const val ANDROID_NS = "http://schemas.android.com/apk/res/android"
private const val MERGED_MANIFEST =
    "build/intermediates/merged_manifests/debug/processDebugManifest/AndroidManifest.xml"

val ALLOWED_PERMISSIONS = listOf(
    "ACCESS_FINE_LOCATION",
    "ACCESS_COARSE_LOCATION",
    "ACCESS_BACKGROUND_LOCATION",
    "FOREGROUND_SERVICE",
    "FOREGROUND_SERVICE_LOCATION",
    "INTERNET",
    "ACCESS_NETWORK_STATE",
    "RECEIVE_BOOT_COMPLETED",
    "POST_NOTIFICATIONS",
    "ACTIVITY_RECOGNITION",
    "SCHEDULE_EXACT_ALARM",
    "SYSTEM_ALERT_WINDOW",
    "READ_CONTACTS",
    "SEND_SMS",
    "CALL_PHONE",
    "ANSWER_PHONE_CALLS",
).map { "android.permission.$it" }

val FORBIDDEN_PERMISSIONS = listOf(
    "CAMERA",
    "RECORD_AUDIO",
    "RECEIVE_SMS",
    "READ_SMS",
    "READ_PHONE_STATE",
    "READ_CALL_LOG",
    "FOREGROUND_SERVICE_CAMERA",
    "FOREGROUND_SERVICE_MICROPHONE",
    "FOREGROUND_SERVICE_PHONE_CALL",
    "PROCESS_OUTGOING_CALLS",
    "WRITE_CONTACTS",
).map { "android.permission.$it" }

val FORBIDDEN_SERVICE_TYPES = listOf("camera", "microphone", "phoneCall")

private fun parse(xml: String): Element = DocumentBuilderFactory.newInstance()
    .apply { isNamespaceAware = true }
    .newDocumentBuilder()
    .parse(xml.byteInputStream())
    .documentElement

private fun Element.elements(tag: String): List<Element> =
    getElementsByTagName(tag).let { nodes -> (0 until nodes.length).map { nodes.item(it) as Element } }

private fun Element.androidAttr(name: String): String = getAttributeNS(ANDROID_NS, name)

/** Declared permissions, without the app-generated `com.jorge.locator.` ones. */
fun declaredPermissions(xml: String): Set<String> {
    val root = parse(xml)
    return (root.elements("uses-permission") + root.elements("uses-permission-sdk-23"))
        .map { it.androidAttr("name") }
        .filterNot { it.startsWith("com.jorge.locator.") }
        .toSet()
}

/** `foregroundServiceType` values per service name. */
fun serviceTypes(xml: String): Map<String, List<String>> = parse(xml).elements("service").associate { service ->
    service.androidAttr("name") to service.androidAttr("foregroundServiceType").split('|').filter { it.isNotEmpty() }
}

/** Violations of FR-FGSERVICE-007/008; empty means accepted. */
fun checkManifest(xml: String): List<String> {
    val declared = declaredPermissions(xml)
    val extra = declared.filterNot { it in ALLOWED_PERMISSIONS }
    val missing = ALLOWED_PERMISSIONS.filterNot { it in declared }.map { "missing $it" }
    val types = serviceTypes(xml).values.flatten().filter { it in FORBIDDEN_SERVICE_TYPES }
    return extra + missing + types
}

/** Reads [file] and checks it; a missing file is a failure naming the path, never a skip. */
fun checkManifest(file: File): List<String> {
    if (!file.isFile) throw AssertionError("merged manifest not found: ${file.path}")
    return checkManifest(file.readText())
}

class ManifestTest {
    private val merged = File(MERGED_MANIFEST)

    private fun mergedXml(): String {
        if (!merged.isFile) throw AssertionError("merged manifest not found: ${merged.path}")
        return merged.readText()
    }

    private fun fixture(
        permissions: List<String> = ALLOWED_PERMISSIONS,
        serviceType: String = "location|shortService",
    ): String = buildString {
        append("""<manifest xmlns:android="$ANDROID_NS" package="com.jorge.locator">""")
        permissions.forEach { append("""<uses-permission android:name="$it" />""") }
        append("<application>")
        append("""<service android:name=".LocationService" android:foregroundServiceType="$serviceType" />""")
        append("</application></manifest>")
    }

    @Test
    fun `TC-089 merged manifest declares exactly the allowed permissions`() {
        assertEquals(ALLOWED_PERMISSIONS.toSet(), declaredPermissions(mergedXml()))
    }

    @Test
    fun `TC-242 reading the battery adds no permission to the allowed ones`() {
        val declared = declaredPermissions(mergedXml())

        assertEquals(
            ALLOWED_PERMISSIONS.toSet() to emptyList<String>(),
            declared to declared.filter { "BATTERY" in it },
        )
    }

    @Test
    fun `TC-159 merged manifest declares the permissions including activity recognition`() {
        val expected = listOf(
            "ACCESS_FINE_LOCATION",
            "ACCESS_COARSE_LOCATION",
            "ACCESS_BACKGROUND_LOCATION",
            "FOREGROUND_SERVICE",
            "FOREGROUND_SERVICE_LOCATION",
            "INTERNET",
            "ACCESS_NETWORK_STATE",
            "RECEIVE_BOOT_COMPLETED",
            "POST_NOTIFICATIONS",
            "ACTIVITY_RECOGNITION",
            "SCHEDULE_EXACT_ALARM",
            "SYSTEM_ALERT_WINDOW",
            "READ_CONTACTS",
            "SEND_SMS",
            "CALL_PHONE",
            "ANSWER_PHONE_CALLS",
        ).map { "android.permission.$it" }.toSet()

        assertEquals(expected, declaredPermissions(mergedXml()))
    }

    @Test
    fun `TC-047 merged manifest declares the earlier permissions plus READ_CONTACTS and no call log or state permission`() {
        val expected = listOf(
            "ACCESS_FINE_LOCATION",
            "ACCESS_COARSE_LOCATION",
            "ACCESS_BACKGROUND_LOCATION",
            "FOREGROUND_SERVICE",
            "FOREGROUND_SERVICE_LOCATION",
            "INTERNET",
            "ACCESS_NETWORK_STATE",
            "RECEIVE_BOOT_COMPLETED",
            "POST_NOTIFICATIONS",
            "ACTIVITY_RECOGNITION",
            "SCHEDULE_EXACT_ALARM",
            "SYSTEM_ALERT_WINDOW",
            "READ_CONTACTS",
            "SEND_SMS",
            "CALL_PHONE",
            "ANSWER_PHONE_CALLS",
        ).map { "android.permission.$it" }.toSet()
        val callPermissions = listOf(
            "READ_PHONE_STATE",
            "READ_CALL_LOG",
            "PROCESS_OUTGOING_CALLS",
            "WRITE_CONTACTS",
        ).map { "android.permission.$it" }
        val declared = declaredPermissions(mergedXml())

        assertEquals(expected to emptyList<String>(), declared to callPermissions.filter { it in declared })
    }

    @Test
    fun `TC-048 the guard rejects an added call permission and accepts READ_CONTACTS alone`() {
        val results = listOf(
            checkManifest(fixture(ALLOWED_PERMISSIONS + "android.permission.READ_CALL_LOG")).any { "READ_CALL_LOG" in it },
            checkManifest(fixture(ALLOWED_PERMISSIONS + "android.permission.READ_PHONE_STATE")).any { "READ_PHONE_STATE" in it },
            checkManifest(fixture(ALLOWED_PERMISSIONS - "android.permission.READ_CONTACTS"))
                .any { "missing android.permission.READ_CONTACTS" in it },
            checkManifest(fixture()).isEmpty(),
        )

        assertEquals(listOf(true, true, true, true), results)
    }

    @Test
    fun `TC-043 contact sync declares READ_CONTACTS and no call log or contact writing permission`() {
        val declared = declaredPermissions(mergedXml())
        val absent = listOf("android.permission.READ_CALL_LOG", "android.permission.WRITE_CONTACTS")

        assertEquals(
            listOf(true, true, emptyList<String>()),
            listOf(
                "android.permission.READ_CONTACTS" in declared,
                checkManifest(fixture()).isEmpty(),
                absent.filter { it in declared },
            ),
        )
    }

    @Test
    fun `TC-044 the guard rejects a permission outside the list naming it`() {
        val extras = listOf("READ_CALL_LOG", "WRITE_CONTACTS", "READ_SMS")

        assertEquals(
            List(3) { true },
            extras.map { name -> checkManifest(fixture(ALLOWED_PERMISSIONS + "android.permission.$name")).any { name in it } },
        )
    }

    @Test
    fun `TC-160 fixtures with an extra look-alike or missing activity recognition are rejected naming it`() {
        val violations = listOf(
            checkManifest(fixture(ALLOWED_PERMISSIONS + "android.permission.CAMERA")),
            checkManifest(fixture(ALLOWED_PERMISSIONS + "android.permission.WRITE_CONTACTS")),
            checkManifest(fixture(ALLOWED_PERMISSIONS + "com.google.android.gms.permission.ACTIVITY_RECOGNITION")),
            checkManifest(fixture(ALLOWED_PERMISSIONS - "android.permission.ACTIVITY_RECOGNITION")),
        )
        val named = listOf(
            "CAMERA",
            "WRITE_CONTACTS",
            "com.google.android.gms.permission.ACTIVITY_RECOGNITION",
            "missing android.permission.ACTIVITY_RECOGNITION",
        )

        assertEquals(
            List(4) { true },
            violations.zip(named).map { (found, name) -> found.isNotEmpty() && found.any { name in it } },
        )
    }

    @Test
    fun `TC-069 high-frequency tracking adds no permission to the list on main`() {
        val expected = listOf(
            "ACCESS_FINE_LOCATION",
            "ACCESS_COARSE_LOCATION",
            "ACCESS_BACKGROUND_LOCATION",
            "FOREGROUND_SERVICE",
            "FOREGROUND_SERVICE_LOCATION",
            "INTERNET",
            "ACCESS_NETWORK_STATE",
            "RECEIVE_BOOT_COMPLETED",
            "POST_NOTIFICATIONS",
            "ACTIVITY_RECOGNITION",
            "SCHEDULE_EXACT_ALARM",
            "SYSTEM_ALERT_WINDOW",
            "READ_CONTACTS",
            "SEND_SMS",
            "CALL_PHONE",
            "ANSWER_PHONE_CALLS",
        ).map { "android.permission.$it" }.toSet()

        assertEquals(expected, declaredPermissions(mergedXml()))
    }

    @Test
    fun `TC-161 fixture with exactly the allowed permissions is accepted`() {
        assertEquals(emptyList<String>(), checkManifest(fixture()))
    }

    @Test
    fun `TC-090 merged manifest declares no forbidden permission or service type`() {
        val xml = mergedXml()
        val found = declaredPermissions(xml).filter { it in FORBIDDEN_PERMISSIONS } +
            serviceTypes(xml).values.flatten().filter { it in FORBIDDEN_SERVICE_TYPES }

        assertEquals(emptyList<String>(), found)
    }

    @Test
    fun `TC-091 fixtures with an extra forbidden or missing item are rejected naming it`() {
        val violations = listOf(
            checkManifest(fixture(ALLOWED_PERMISSIONS + "android.permission.CAMERA")),
            checkManifest(fixture(ALLOWED_PERMISSIONS + "android.permission.WRITE_CONTACTS")),
            checkManifest(fixture(ALLOWED_PERMISSIONS + "android.permission.RECORD_AUDIO")),
            checkManifest(fixture(serviceType = "location|camera")),
            checkManifest(fixture(ALLOWED_PERMISSIONS - "android.permission.RECEIVE_BOOT_COMPLETED")),
        )
        val named = listOf("CAMERA", "WRITE_CONTACTS", "RECORD_AUDIO", "camera", "missing android.permission.RECEIVE_BOOT_COMPLETED")

        assertEquals(
            List(5) { true },
            violations.zip(named).map { (found, name) -> found.isNotEmpty() && found.any { name in it } },
        )
    }

    @Test
    fun `TC-092 app-generated permission is accepted`() {
        val xml = fixture(ALLOWED_PERMISSIONS + "com.jorge.locator.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION")

        assertEquals(emptyList<String>(), checkManifest(xml))
    }

    @Test
    fun `TC-070 merged manifest adds SEND_SMS, CALL_PHONE and ANSWER_PHONE_CALLS to the previous list`() {
        val previous = listOf(
            "ACCESS_FINE_LOCATION",
            "ACCESS_COARSE_LOCATION",
            "ACCESS_BACKGROUND_LOCATION",
            "FOREGROUND_SERVICE",
            "FOREGROUND_SERVICE_LOCATION",
            "INTERNET",
            "ACCESS_NETWORK_STATE",
            "RECEIVE_BOOT_COMPLETED",
            "POST_NOTIFICATIONS",
            "ACTIVITY_RECOGNITION",
            "SCHEDULE_EXACT_ALARM",
            "SYSTEM_ALERT_WINDOW",
            "READ_CONTACTS",
        )
        val expected = (previous + listOf("SEND_SMS", "CALL_PHONE", "ANSWER_PHONE_CALLS")).map { "android.permission.$it" }

        assertEquals(expected.toSet(), declaredPermissions(mergedXml()))
    }

    @Test
    fun `TC-070 merged manifest declares none of the forbidden permissions nor phoneCall, camera, microphone types`() {
        val xml = mergedXml()
        val forbidden = listOf(
            "RECEIVE_SMS",
            "READ_SMS",
            "READ_CALL_LOG",
            "READ_PHONE_STATE",
            "PROCESS_OUTGOING_CALLS",
            "CAMERA",
            "RECORD_AUDIO",
        ).map { "android.permission.$it" }
        val found = declaredPermissions(xml).filter { it in forbidden } +
            serviceTypes(xml).values.flatten().filter { it in listOf("phoneCall", "camera", "microphone") }

        assertEquals(emptyList<String>(), found)
    }

    @Test
    fun `TC-070 the guard rejects any other permission and accepts the three new ones`() {
        val results = listOf(
            checkManifest(fixture()).isEmpty(),
            checkManifest(fixture(ALLOWED_PERMISSIONS + "android.permission.RECEIVE_SMS")).any { "RECEIVE_SMS" in it },
            checkManifest(fixture(ALLOWED_PERMISSIONS + "android.permission.BLUETOOTH_CONNECT")).any { "BLUETOOTH_CONNECT" in it },
            checkManifest(fixture(ALLOWED_PERMISSIONS - "android.permission.SEND_SMS")).any { "missing android.permission.SEND_SMS" in it },
        )

        assertEquals(List(4) { true }, results)
    }

    @Test
    fun `TC-093 a missing manifest fails naming the file`() {
        val path = "build/does-not-exist/AndroidManifest.xml"

        val error = assertThrows(AssertionError::class.java) { checkManifest(File(path)) }

        assertTrue(error.message.orEmpty().contains(path))
    }

    @Test
    fun `TC-094 merged manifest declares the location service type and a boot receiver`() {
        val root = parse(mergedXml())
        val serviceHasLocation = root.elements("service")
            .filter { it.androidAttr("name").endsWith(".LocationService") }
            .any { "location" in it.androidAttr("foregroundServiceType").split('|') }
        val bootReceiver = root.elements("receiver").any { receiver ->
            receiver.elements("action").any { it.androidAttr("name") == "android.intent.action.BOOT_COMPLETED" }
        }

        assertEquals(listOf(true, true), listOf(serviceHasLocation, bootReceiver))
    }

    @Test
    fun `TC-030 merged manifest adds exactly the exact alarm and overlay permissions`() {
        val previous = ALLOWED_PERMISSIONS.toSet() -
            setOf("android.permission.SCHEDULE_EXACT_ALARM", "android.permission.SYSTEM_ALERT_WINDOW")

        assertEquals(
            setOf("android.permission.SCHEDULE_EXACT_ALARM", "android.permission.SYSTEM_ALERT_WINDOW"),
            declaredPermissions(mergedXml()) - previous,
        )
    }

    @Test
    fun `TC-030 fixtures with another extra permission or without one of the two are rejected naming it`() {
        val violations = listOf(
            checkManifest(fixture(ALLOWED_PERMISSIONS + "android.permission.CAMERA")),
            checkManifest(fixture(ALLOWED_PERMISSIONS - "android.permission.SCHEDULE_EXACT_ALARM")),
            checkManifest(fixture(ALLOWED_PERMISSIONS - "android.permission.SYSTEM_ALERT_WINDOW")),
        )
        val named = listOf(
            "CAMERA",
            "missing android.permission.SCHEDULE_EXACT_ALARM",
            "missing android.permission.SYSTEM_ALERT_WINDOW",
        )

        assertEquals(
            listOf(emptyList<String>(), List(3) { true }),
            listOf(
                checkManifest(fixture()),
                violations.zip(named).map { (found, name) -> found.isNotEmpty() && found.any { name in it } },
            ),
        )
    }

    @Test
    fun `TC-031 the clock kiosk is a single, hidden from recents, not exported activity`() {
        val activity = parse(mergedXml()).elements("activity")
            .firstOrNull { it.androidAttr("name").endsWith(".kiosk.ClockLockActivity") }
        val attributes = activity?.let {
            listOf(it.androidAttr("launchMode"), it.androidAttr("excludeFromRecents"), it.androidAttr("exported"))
        }

        assertEquals(listOf("singleInstance", "true", "false"), attributes)
    }

    @Test
    fun `TC-031 the kiosk receiver takes the change alarm and the time and zone broadcasts, not exported`() {
        val receiver = parse(mergedXml()).elements("receiver")
            .firstOrNull { it.androidAttr("name").endsWith(".kiosk.KioskReceiver") }
        val seen = receiver?.let { r ->
            r.androidAttr("exported") to r.elements("action").map { it.androidAttr("name") }.toSet()
        }

        assertEquals(
            "false" to setOf(
                "com.jorge.locator.action.KIOSK_CHANGE",
                "android.intent.action.TIME_SET",
                "android.intent.action.TIMEZONE_CHANGED",
            ),
            seen,
        )
    }
}
