package com.jorge.locator.calls

import com.jorge.locator.calls.CallMode.ALL_CONTACTS
import com.jorge.locator.calls.CallMode.EXPLICIT_LIST
import kotlinx.coroutines.runBlocking
import okhttp3.mockwebserver.MockResponse
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.PrintStream

/** No call record is stored, sent or logged (FR-CALLSCREEN-018..020). */
class CallsPrivacyTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private val rigs = mutableListOf<CallsChannelRig>()

    private fun device(saved: CallPolicy?): CallsChannelRig =
        CallsChannelRig(tmp.newFolder(), CallsRig(tmp.newFolder(), saved)).also { rigs += it }

    @After
    fun stop() = rigs.forEach { it.close() }

    /** Digits and words that a call record would contain; the allowed number of the policy is not among them. */
    private val callData = listOf("600000002", "600000003", "112", "Example A", "INCOMING", "OUTGOING", "BLOCK", "ALLOW", "$T0")

    /** Allowed, blocked, hidden and emergency calls in both directions, with an agenda read and a failing one. */
    private fun decideEverything(r: CallsRig) {
        r.contacts.entries += "+34600000003"
        r.out("+34600000001")
        r.out("+34600000002")
        r.inc("+34600000002")
        r.inc(null)
        r.out("112")
        r.screener.replacePolicy(policy(ALL_CONTACTS))
        r.out("+34600000003")
        r.contacts.failing = true
        r.inc("+34600000003")
        r.contacts.failing = false
        r.screener.replacePolicy(policy(EXPLICIT_LIST, "+34600000001"))
    }

    @Test
    fun `TC-037 the only call data in private storage is the saved policy and the return window end`() {
        val d = device(policy(EXPLICIT_LIST, "+34600000001"))
        d.api.policyAnswers += policyBody(policyJson("EXPLICIT_LIST", "+34600000001"))
        runBlocking { d.policies.onServiceStarted() }

        decideEverything(d.rig)
        val files = filesUnder(d.rig.dir)
        val leaks = files.flatMap { file ->
            val text = String(file.readBytes(), Charsets.ISO_8859_1)
            callData.filter { it in text }.map { "${file.name}: $it" }
        }

        assertEquals(listOf(POLICY_FILE, WINDOW_FILE) to emptyList<String>(), files.map { it.name }.sorted() to leaks)
    }

    @Test
    fun `TC-038 the server receives no call data, only the policy request with the device id`() {
        val d = device(policy(EXPLICIT_LIST, "+34600000001"))
        d.api.policyAnswers += policyBody(policyJson("EXPLICIT_LIST", "+34600000001"))
        val (side, socket) = d.connected()
        socket.send(callCommand(1))
        side.nextMessage()

        decideEverything(d.rig)
        socket.send(callCommand(2, "REQUEST_LOCATION"))
        side.nextMessage()
        val sent = d.api.all.map { "${it.method} ${it.path}" } + d.api.bodies + side.received.toList()
        val leaks = sent.filter { line -> callData.any { it in line } }
        val policyRequests = d.api.all.filter { it.path.orEmpty().startsWith("/policies/") }
            .map { "${it.method} ${it.path} ${it.bodySize}" }

        assertEquals(
            emptyList<String>() to listOf("GET /policies/$CALLS_DEVICE/call 0"),
            leaks to policyRequests,
        )
    }

    @Test
    fun `TC-039 no decision path writes call data to the standard output or error`() {
        val captured = ByteArrayOutputStream()
        val sink = PrintStream(captured, true)
        val (out, err) = System.out to System.err
        System.setOut(sink)
        System.setErr(sink)
        try {
            val d = device(policy(EXPLICIT_LIST, "+34600000001"))
            decideEverything(d.rig)
            d.rig.role.isHeld = false
            d.rig.out("+34600000002")
            d.api.policyAnswers += policyBody("{not json")
            d.api.policyAnswers += MockResponse().setResponseCode(500)
            runBlocking {
                d.policies.onServiceStarted()
                d.policies.updatePolicy()
            }
        } finally {
            System.setOut(out)
            System.setErr(err)
        }
        val text = captured.toString()

        assertEquals(emptyList<String>(), listOf("600000001", "600000002", "600000003", "Example A").filter { it in text })
    }

    /** Unit tests run from the app module directory. */
    private val callsSources: File =
        listOf(File("src/main/java/com/jorge/locator/calls"), File("apps/locator/app/src/main/java/com/jorge/locator/calls"))
            .first { it.isDirectory }

    @Test
    fun `TC-052 TC-069 the call screening sources use only the allowed sinks, the window store being the one new writer`() {
        val onlyIn = mapOf(
            "okhttp3" to setOf("CallPolicyHttp.kt"),
            "writeAtomically" to setOf("CallPolicyStore.kt", "ReturnWindowStore.kt"),
            "ContentResolver" to setOf("AndroidContactBook.kt"),
            "contentResolver" to setOf("AndroidContactBook.kt"),
            "PhoneNumberUtils" to setOf("AndroidEmergencyNumbers.kt"),
            "RoleManager" to setOf("AndroidCallRole.kt"),
        )
        val never = listOf(
            "android.util.Log",
            "Log.",
            "Timber",
            "println",
            "CallLog",
            "TelephonyManager",
            "PhoneStateListener",
            "TelephonyCallback",
            "SharedPreferences",
            "openFileOutput",
            "SQLite",
            "FileWriter",
            "FileOutputStream",
            "writeText",
            "writeBytes",
        )
        val files = callsSources.walk().filter { it.extension == "kt" }.toList()
        val violations = files.flatMap { file ->
            val text = file.readText()
            onlyIn.filter { (sink, owners) -> sink in text && file.name !in owners }.map { "${file.name}: ${it.key}" } +
                never.filter { it in text }.map { "${file.name}: $it" }
        }

        assertEquals(emptyList<String>(), violations)
    }

    /** Unit tests run from the app module directory. */
    private val manifest: File =
        listOf(File("src/main/AndroidManifest.xml"), File("apps/locator/app/src/main/AndroidManifest.xml"))
            .first { it.isFile }

    @Test
    fun `TC-069 the manifest declares READ_CONTACTS and, for the anti-theft alerts only, the SMS and call permissions`() {
        val declared = Regex("<uses-permission\\s+android:name=\"([^\"]+)\"").findAll(manifest.readText())
            .map { it.groupValues[1] }.toSet()

        assertEquals(
            setOf(
                "android.permission.ACCESS_FINE_LOCATION",
                "android.permission.ACCESS_COARSE_LOCATION",
                "android.permission.ACCESS_BACKGROUND_LOCATION",
                "android.permission.POST_NOTIFICATIONS",
                "android.permission.FOREGROUND_SERVICE",
                "android.permission.FOREGROUND_SERVICE_LOCATION",
                "android.permission.ACCESS_NETWORK_STATE",
                "android.permission.INTERNET",
                "android.permission.RECEIVE_BOOT_COMPLETED",
                "android.permission.ACTIVITY_RECOGNITION",
                "android.permission.SCHEDULE_EXACT_ALARM",
                "android.permission.SYSTEM_ALERT_WINDOW",
                "android.permission.READ_CONTACTS",
                "android.permission.SEND_SMS",
                "android.permission.CALL_PHONE",
                "android.permission.ANSWER_PHONE_CALLS",
            ),
            declared,
        )
    }

    @Test
    fun `TC-069 the window store writes only one instant`() {
        val store = callsSources.resolve("ReturnWindowStore.kt").readText()
        val writes = Regex("writeAtomically\\((.*)\\)\\s*$", RegexOption.MULTILINE).findAll(store).map { it.groupValues[1].trim() }.toList()

        assertEquals(listOf("file, endMs.toString()"), writes)
    }
}
