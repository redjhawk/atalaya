@file:OptIn(ExperimentalCoroutinesApi::class)

package com.jorge.locator.contacts

import android.Manifest.permission.READ_CONTACTS
import com.jorge.locator.FakePermissionState
import com.jorge.locator.VirtualClock
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.Job
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import okhttp3.HttpUrl
import okhttp3.OkHttpClient
import okhttp3.mockwebserver.Dispatcher
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import okhttp3.mockwebserver.RecordedRequest
import okhttp3.mockwebserver.SocketPolicy
import java.io.File
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit

// Fake example values only: device `device-test-001`, names `Ana Ejemplo`..., numbers `600 000 001`, `+1 555-555-0101`.

const val DEVICE = "device-test-001"

/** A fixed instant, 1 January 2026 00:00 UTC. */
const val T0 = 1_767_225_600_000L

const val SYNC_FILE = "contact-sync.json"

const val SECOND = 1_000L
const val MINUTE = 60 * SECOND
const val HOUR = 60 * MINUTE
const val DAY = 24 * HOUR

const val SYNC_PATH = "/contacts/$DEVICE/sync"
const val POLICY_PATH = "/policies/$DEVICE/call"

/** One agenda contact with the extra fields a real one has; only [name] and [numbers] may ever leave. */
data class FakeContact(
    val name: String?,
    val numbers: List<String>,
    val email: String = "ana.ejemplo@example.invalid",
    val notes: String = "nota-secreta-ejemplo",
    val photo: String = "foto-ejemplo-base64",
    val address: String = "Calle Falsa 123",
)

fun contact(name: String?, vararg numbers: String) = FakeContact(name, numbers.toList())

/**
 * The agenda. [contacts] is what it holds now; [reads] counts reads; [failure] makes a read throw it; [onRead] runs
 * at each read (the rig records the order of events through it).
 */
class FakeContactSource(vararg initial: FakeContact) : ContactSource {
    val contacts = CopyOnWriteArrayList(initial.toList())

    @Volatile
    var reads = 0
        private set

    @Volatile
    var failure: Exception? = null

    @Volatile
    var onRead: () -> Unit = {}

    override fun read(): List<RawContact> {
        reads++
        onRead()
        failure?.let { throw it }
        return contacts.map { RawContact(it.name, it.numbers) }
    }
}

/** How the server side answers one sync attempt. */
sealed interface Answer {
    data class Status(val code: Int) : Answer

    /** Nothing listens: the connection is refused. */
    data object Refused : Answer

    /** The server accepts the connection and never answers. */
    data object NoResponse : Answer
}

/** `GET /policies/{device}/call` and `POST /contacts/{device}/sync` of the test server. */
class ContactsApi : Dispatcher() {
    /** Policy answers in order; when empty, 404. */
    val policyAnswers = LinkedBlockingQueue<MockResponse>()

    /** Sync answers in order; when empty, 200. */
    val syncAnswers = LinkedBlockingQueue<MockResponse>()

    /** "METHOD path" of every request received, in order. */
    val requests = CopyOnWriteArrayList<String>()

    /** Body of every sync request received, in order. */
    val syncBodies = CopyOnWriteArrayList<String>()

    @Volatile
    var onRequest: (String) -> Unit = {}

    override fun dispatch(request: RecordedRequest): MockResponse {
        val line = "${request.method} ${request.path}"
        requests += line
        onRequest(line)
        return when (request.path) {
            POLICY_PATH -> policyAnswers.poll() ?: MockResponse().setResponseCode(404)
            SYNC_PATH -> {
                syncBodies += request.body.readUtf8()
                syncAnswers.poll() ?: MockResponse().setResponseCode(200).setBody("""{"contacts":1}""")
            }
            else -> MockResponse().setResponseCode(404)
        }
    }
}

fun policyAnswer(region: String): MockResponse = MockResponse()
    .setHeader("Content-Type", "application/json")
    .setBody("""{"mode":"ALL_CONTACTS","allowed_numbers":["+15555550101"],"default_region":"$region"}""")

fun status(code: Int): MockResponse = MockResponse().setResponseCode(code)

/** A URL where nothing listens. */
fun deadUrl(): HttpUrl {
    val probe = MockWebServer()
    probe.start()
    val url = probe.url("/")
    probe.shutdown()
    return url
}

/** The entries of a sync body as (name, number) pairs. */
fun entries(body: String): List<Pair<String, String>> =
    Json.parseToJsonElement(body).jsonObject.getValue("contacts").jsonArray.map {
        val o = it.jsonObject
        o.getValue("name").jsonPrimitive.content to o.getValue("number").jsonPrimitive.content
    }

fun topKeys(body: String): Set<String> = Json.parseToJsonElement(body).jsonObject.keys

fun entryKeys(body: String): List<Set<String>> =
    Json.parseToJsonElement(body).jsonObject["contacts"]?.jsonArray.orEmpty().map { (it as JsonObject).keys }

/**
 * One device's contact sync on virtual time: the real [ContactSync], [SyncStore] over [dir] and [ContactsHttp]
 * against a local server, with a fake agenda and permission. [at] moves virtual time to T0+ms. [recreate] is a new
 * process over the same storage. Sync attempts are recorded at the network seam ([sendTimes], ms after T0) with the
 * number in flight; [holdNext] keeps the next attempt in flight until it is completed.
 */
class ContactRig(
    private val test: TestScope,
    val dir: File,
    granted: Boolean = true,
    val source: FakeContactSource = FakeContactSource(),
) {
    val server = MockWebServer()
    val api = ContactsApi()
    val permissions = if (granted) FakePermissionState(READ_CONTACTS) else FakePermissionState()
    val clock = VirtualClock(test.testScheduler, T0)
    private val http = ContactsHttp(OkHttpClient.Builder().readTimeout(1, TimeUnit.SECONDS).build())
    private val url: HttpUrl
    private val dead = deadUrl()

    /** Every request goes nowhere (airplane mode) while true. */
    @Volatile
    var offline = false

    /** Only the policy request goes nowhere while true. */
    @Volatile
    var policyDown = false

    /** Answers for the next sync attempts, consumed in order before [ContactsApi.syncAnswers]. */
    val script = LinkedBlockingQueue<Answer>()

    /** "policy", "read" and "sync" in the order they happened. */
    val events = CopyOnWriteArrayList<String>()

    val sendTimes = CopyOnWriteArrayList<Long>()
    var inFlight = 0
        private set
    var maxInFlight = 0
        private set
    var holdNext: CompletableDeferred<Unit>? = null

    private var process = Job()
    lateinit var sync: ContactSync
        private set

    init {
        dir.mkdirs()
        server.dispatcher = api
        server.start()
        url = server.url("/")
        api.onRequest = { line -> events += if (line.endsWith("/call")) "policy" else "sync" }
        source.onRead = { events += "read" }
    }

    private val network = object : ContactsNetwork {
        override suspend fun region(): String? = http.fetchRegion(if (offline || policyDown) dead else url, DEVICE)

        override suspend fun send(body: String): Boolean {
            sendTimes += clock.nowMs() - T0
            inFlight++
            maxInFlight = maxOf(maxInFlight, inFlight)
            try {
                holdNext?.let {
                    holdNext = null
                    it.await()
                }
                val target = when (val answer = script.poll()) {
                    Answer.Refused -> dead
                    Answer.NoResponse -> url.also {
                        api.syncAnswers.put(MockResponse().setSocketPolicy(SocketPolicy.NO_RESPONSE))
                    }
                    is Answer.Status -> url.also { api.syncAnswers.put(status(answer.code)) }
                    null -> url
                }
                return http.send(if (offline) dead else target, DEVICE, body)
            } finally {
                inFlight--
            }
        }
    }

    init {
        sync = build()
    }

    private fun build(): ContactSync {
        process = Job(test.backgroundScope.coroutineContext[Job])
        val scope = CoroutineScope(test.backgroundScope.coroutineContext + process)
        return ContactSync(clock, permissions, source, network, SyncStore(dir), scope)
    }

    /** The process dies and a new one starts over the same storage (nothing is called on the new engine yet). */
    fun recreate() {
        process.cancel()
        test.runCurrent()
        sync = build()
    }

    fun start() = sync.serviceStarted().also { test.runCurrent() }

    fun changed() = sync.agendaChanged().also { test.runCurrent() }

    fun networkBack() = sync.networkAvailable().also { test.runCurrent() }

    fun at(ms: Long) {
        val delta = T0 + ms - clock.nowMs()
        if (delta > 0) test.advanceTimeBy(delta)
        test.runCurrent()
    }

    val syncBodies: List<String>
        get() = api.syncBodies.toList()

    val lastEntries: List<Pair<String, String>>
        get() = api.syncBodies.lastOrNull()?.let { entries(it) }.orEmpty()

    fun grant() {
        permissions.granted += READ_CONTACTS
    }

    fun revoke() {
        permissions.granted -= READ_CONTACTS
    }

    fun close() {
        process.cancel()
        runCatching { server.shutdown() }
    }
}

/** Runs [block] on a [ContactRig] over [dir] holding [contacts], on virtual time, and closes it. */
fun contactTest(dir: File, vararg contacts: FakeContact, granted: Boolean = true, block: ContactRig.() -> Unit) =
    runTest {
        val rig = ContactRig(this, dir, granted, FakeContactSource(*contacts))
        try {
            rig.block()
        } finally {
            rig.close()
        }
    }
