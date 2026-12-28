// Not automated here (see testcases.md): TC-001 to TC-016 are server cases and belong to the server sub-issue.
package com.jorge.locator.antitheft

import com.jorge.locator.status.AntiTheftButton
import com.jorge.locator.status.AntiTheftSection
import com.jorge.locator.status.AntiTheftView
import com.jorge.locator.status.presentAntiTheft
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.test.TestCoroutineScheduler
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.setMain
import kotlinx.coroutines.withContext
import okhttp3.HttpUrl
import okhttp3.OkHttpClient
import okhttp3.mockwebserver.Dispatcher
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import okhttp3.mockwebserver.RecordedRequest
import okhttp3.mockwebserver.SocketPolicy
import java.io.Closeable
import java.io.File
import java.time.ZoneId
import java.time.ZoneOffset
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit

// Fake example values only. 1893499500000 is 2030-01-01T12:05:00Z, 14:05 in UTC+2.

const val DEVICE = "device-example-1"
const val ENDS_AT = 1_893_499_500_000L
val PLUS_TWO: ZoneId = ZoneOffset.ofHours(2)

/** Header the fake identity hook of the shared client adds; proves the request went through that client. */
const val IDENTITY_HEADER = "X-Example-Identity"
const val IDENTITY_VALUE = "example-identity"

const val STATUS_PATH = "/anti-theft-status/device-example-1"
const val ACTIVATE_PATH = "/anti-theft-status/device-example-1/activate"

const val INACTIVE_BODY = """{"active":false,"ends_at":null}"""
const val ACTIVE_BODY = """{"active":true,"ends_at":1893499500000}"""

fun json(code: Int, body: String): MockResponse =
    MockResponse().setResponseCode(code).setHeader("Content-Type", "application/json").setBody(body)

fun plain(code: Int, body: String): MockResponse =
    MockResponse().setResponseCode(code).setHeader("Content-Type", "text/plain").setBody(body)

fun noAnswer(): MockResponse = MockResponse().setSocketPolicy(SocketPolicy.NO_RESPONSE)

fun dropped(): MockResponse = MockResponse().setSocketPolicy(SocketPolicy.DISCONNECT_AT_START)

val CONSULTING = AntiTheftSection("Modo antirrobo", "Modo antirrobo: consultando…", null, null)
val ACTIVE_1405 = AntiTheftSection("Modo antirrobo", "Modo antirrobo: activo hasta 14:05", null, null)
val INACTIVE = AntiTheftSection("Modo antirrobo", "Modo antirrobo: inactivo", null, AntiTheftButton.ACTIVATE)
val QUERY_FAILED =
    AntiTheftSection("Modo antirrobo", "Modo antirrobo: no se pudo consultar", null, AntiTheftButton.RETRY)
val ACTIVATING = AntiTheftSection("Modo antirrobo", "Modo antirrobo: activando…", null, null)
val ACTIVATION_FAILED = AntiTheftSection(
    "Modo antirrobo",
    "Modo antirrobo: inactivo",
    "No se pudo activar el modo antirrobo",
    AntiTheftButton.ACTIVATE,
)

/** The device API: answers the status query from [statusAnswers] and the activation from [activateAnswers]. */
class AntiTheftApi : Dispatcher() {
    val statusAnswers = LinkedBlockingQueue<MockResponse>()
    val activateAnswers = LinkedBlockingQueue<MockResponse>()
    val requests = CopyOnWriteArrayList<RecordedRequest>()

    @Volatile
    private var gate: CountDownLatch? = null

    /** The next requests wait until [release]. */
    fun hold() {
        gate = CountDownLatch(1)
    }

    fun release() {
        gate?.countDown()
        gate = null
    }

    override fun dispatch(request: RecordedRequest): MockResponse {
        requests += request
        gate?.await(10, TimeUnit.SECONDS)
        val answers = when (request.method) {
            "GET" -> statusAnswers
            "POST" -> activateAnswers
            else -> return MockResponse().setResponseCode(405)
        }
        return answers.poll() ?: MockResponse().setResponseCode(404)
    }

    val methodsAndPaths: List<String>
        get() = requests.map { "${it.method} ${it.path}" }

    fun count(method: String): Int = requests.count { it.method == method }
}

/**
 * The real [AntiTheft] over the real [AntiTheftHttp] against a local server. The main dispatcher and the scope run on
 * a test scheduler, which is the injected clock: [advance] moves it without waiting.
 */
@OptIn(ExperimentalCoroutinesApi::class)
class AntiTheftRig(
    val deviceId: String = DEVICE,
    timeoutMs: Long = 5_000,
    val zone: ZoneId = PLUS_TWO,
) : Closeable {
    val server = MockWebServer()
    val api = AntiTheftApi()
    private val scheduler = TestCoroutineScheduler()
    private val main = UnconfinedTestDispatcher(scheduler)
    private val scope = CoroutineScope(SupervisorJob() + main)
    val http: OkHttpClient = OkHttpClient.Builder()
        .addInterceptor { it.proceed(it.request().newBuilder().header(IDENTITY_HEADER, IDENTITY_VALUE).build()) }
        .build()
    val client = AntiTheftHttp(http, timeoutMs)
    var url: HttpUrl
    val seen = CopyOnWriteArrayList<AntiTheftView>()
    val antiTheft: AntiTheft

    init {
        Dispatchers.setMain(main)
        server.dispatcher = api
        server.start()
        url = server.url("/")
        val network = object : AntiTheftNetwork {
            override suspend fun status() = withContext(Dispatchers.IO) { client.status(url, deviceId) }

            override suspend fun activate() = withContext(Dispatchers.IO) { client.activate(url, deviceId) }
        }
        lateinit var holder: AntiTheft
        holder = AntiTheft(network, scope) { seen += holder.view }
        antiTheft = holder
    }

    /** What the section shows now. */
    val section: AntiTheftSection
        get() = presentAntiTheft(antiTheft.view, zone)

    /** The screen opens (onResume) and the query, if any, completes. */
    fun open() {
        antiTheft.refresh()
        settle()
    }

    /** The screen returns to foreground. */
    fun foreground() {
        antiTheft.refresh()
        settle()
    }

    fun tapActivate() {
        antiTheft.activate()
        settle()
    }

    fun tapRetry() {
        antiTheft.refresh()
        settle()
    }

    /** Starts the action with the server holding the answer; returns once the server has received [requests]. */
    fun held(requests: Int = 1, action: () -> Unit) {
        api.hold()
        action()
        val until = System.currentTimeMillis() + 2_000
        while (api.requests.size < requests && System.currentTimeMillis() < until) Thread.sleep(5)
    }

    fun release() {
        api.release()
        settle()
    }

    /** No server listens on the device API address. */
    fun refuse() {
        val dead = MockWebServer()
        dead.start()
        url = dead.url("/")
        dead.shutdown()
    }

    fun advance(ms: Long) {
        scheduler.advanceTimeBy(ms)
        scheduler.runCurrent()
    }

    private fun settle() {
        val job = scope.coroutineContext[Job]!!
        waitFor { job.children.none { it.isActive } }
    }

    override fun close() {
        api.release()
        scope.cancel()
        Dispatchers.resetMain()
        http.dispatcher.executorService.shutdown()
        http.connectionPool.evictAll()
        server.shutdown()
    }
}

fun <T> antiTheftTest(
    deviceId: String = DEVICE,
    timeoutMs: Long = 5_000,
    zone: ZoneId = PLUS_TWO,
    body: AntiTheftRig.() -> T,
): T = AntiTheftRig(deviceId, timeoutMs, zone).use { it.body() }

fun waitFor(condition: () -> Boolean) {
    val until = System.currentTimeMillis() + 10_000
    while (!condition()) {
        check(System.currentTimeMillis() < until) { "timed out" }
        Thread.sleep(5)
    }
}

/** Unit tests run from the app module directory. */
fun locatorFile(path: String): File =
    listOf(File(path), File("apps/locator/app/$path"), File("apps/locator/${path.removePrefix("../")}"))
        .first { it.exists() }
