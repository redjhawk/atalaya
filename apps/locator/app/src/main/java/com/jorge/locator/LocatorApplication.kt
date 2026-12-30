package com.jorge.locator

import android.app.Application
import com.jorge.locator.alerts.AlertCallGuard
import com.jorge.locator.alerts.AlertEngine
import com.jorge.locator.alerts.AlertStore
import com.jorge.locator.alerts.AlertsHttp
import com.jorge.locator.alerts.AndroidDialer
import com.jorge.locator.alerts.AndroidEndAlarm
import com.jorge.locator.alerts.AndroidSmsSender
import com.jorge.locator.alerts.ClockPause
import com.jorge.locator.alerts.HttpAlertsApi
import com.jorge.locator.alerts.LastFix
import com.jorge.locator.antitheft.AntiTheftHttp
import com.jorge.locator.antitheft.AntiTheftNetwork
import com.jorge.locator.antitheft.AntiTheftReply
import com.jorge.locator.antitheft.AntiTheftStore
import com.jorge.locator.antitheft.AntiTheftTracking
import com.jorge.locator.calls.AndroidCallRole
import com.jorge.locator.calls.AndroidContactBook
import com.jorge.locator.calls.AndroidEmergencyNumbers
import com.jorge.locator.calls.CallPolicies
import com.jorge.locator.calls.CallPolicyHttp
import com.jorge.locator.calls.CallPolicyStore
import com.jorge.locator.calls.CallScreener
import com.jorge.locator.calls.ReturnWindowStore
import com.jorge.locator.commands.CommandHttp
import com.jorge.locator.commands.DoneCommands
import com.jorge.locator.commands.CommandChannel
import com.jorge.locator.commands.MainLooperScheduler
import com.jorge.locator.contacts.AndroidContactSource
import com.jorge.locator.contacts.ContactSync
import com.jorge.locator.contacts.ContactsHttp
import com.jorge.locator.contacts.ContactsNetwork
import com.jorge.locator.contacts.SyncStore
import com.jorge.locator.enrolment.AndroidKeyStoreDeviceKey
import com.jorge.locator.enrolment.Enrolment
import com.jorge.locator.enrolment.mutualTlsHttp
import com.jorge.locator.kiosk.AndroidChangeAlarm
import com.jorge.locator.kiosk.AndroidKioskSurface
import com.jorge.locator.kiosk.Kiosk
import com.jorge.locator.kiosk.KioskController
import com.jorge.locator.kiosk.LockSchedulesHttp
import com.jorge.locator.kiosk.kioskController
import com.jorge.locator.kiosk.SystemZone
import com.jorge.locator.location.Fix
import com.jorge.locator.location.WallClock
import com.jorge.locator.queue.DeviceIdStore
import com.jorge.locator.queue.OfflineQueue
import com.jorge.locator.queue.QueueSender
import com.jorge.locator.queue.TelemetryClient
import com.jorge.locator.service.AndroidConnectivity
import com.jorge.locator.service.deviceName
import com.jorge.locator.status.AndroidPermissionState
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File
import java.util.concurrent.TimeUnit

/** Holds the single offline queue, sender and enrolment of the process. */
class LocatorApplication : Application() {
    lateinit var queue: OfflineQueue
        private set
    lateinit var sender: QueueSender
        private set
    lateinit var enrolment: Enrolment
        private set
    lateinit var commands: CommandChannel
        private set
    lateinit var kioskController: KioskController
        private set
    lateinit var kiosk: Kiosk
        private set
    lateinit var callScreener: CallScreener
        private set
    lateinit var callPolicies: CallPolicies
        private set
    lateinit var contactSync: ContactSync
        private set
    lateinit var antiTheftTracking: AntiTheftTracking
        private set
    lateinit var antiTheftNetwork: AntiTheftNetwork
        private set
    lateinit var alerts: AlertEngine
        private set
    private lateinit var deviceIds: DeviceIdStore

    /** The newest fix of the process (tracking point or one-shot), for the alert SMS; never persisted. */
    @Volatile
    private var lastFix: Fix? = null

    /** Keeps [fix] when it is newer than the one held. */
    fun noteFix(fix: Fix?) {
        if (fix == null) return
        synchronized(this) {
            if (lastFix.let { it == null || it.ts <= fix.ts }) lastFix = fix
        }
    }

    /** The device id, or null when it cannot be read or created. */
    fun deviceId(): String? = try {
        deviceIds.id()
    } catch (e: java.io.IOException) {
        null
    }

    override fun onCreate() {
        super.onCreate()
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
        queue = OfflineQueue(filesDir, WallClock)
        deviceIds = DeviceIdStore(filesDir) { deviceName() }
        enrolment = Enrolment(File(filesDir, "enrolment"), AndroidKeyStoreDeviceKey(), deviceIds::id, WallClock)
        val http = mutualTlsHttp(enrolment::tlsIdentity)
        val connectivity = AndroidConnectivity(this)
        sender = QueueSender(
            queue,
            TelemetryClient(http),
            deviceIds,
            enrolment::sendingApi,
            connectivity,
            WallClock,
            scope,
        )
        sender.start()
        val contactsHttp = ContactsHttp(http)
        val contactsNetwork = object : ContactsNetwork {
            override suspend fun region(): String? = withContext(Dispatchers.IO) {
                val api = enrolment.sendingApi()
                val id = deviceId()
                if (api == null || id == null) null else contactsHttp.fetchRegion(api, id)
            }

            override suspend fun send(body: String): Boolean = withContext(Dispatchers.IO) {
                val api = enrolment.sendingApi()
                val id = deviceId()
                api != null && id != null && contactsHttp.send(api, id, body)
            }
        }
        contactSync = ContactSync(
            WallClock,
            AndroidPermissionState(this),
            AndroidContactSource(this),
            contactsNetwork,
            SyncStore(filesDir),
            scope,
        )
        connectivity.onAvailable { contactSync.networkAvailable() }
        commands = CommandChannel(
            http.newBuilder().pingInterval(25, TimeUnit.SECONDS).build(),
            enrolment::sendingApi,
            ::deviceId,
            connectivity,
            MainLooperScheduler,
            scope,
            CommandHttp(http),
            DoneCommands(filesDir),
        )
        kioskController = kioskController(
            filesDir,
            WallClock,
            SystemZone,
            AndroidKioskSurface(this),
            AndroidChangeAlarm(this),
        )
        val schedules = LockSchedulesHttp(http)
        kiosk = Kiosk(kioskController) {
            withContext(Dispatchers.IO) {
                val api = enrolment.sendingApi()
                val id = deviceId()
                if (api == null || id == null) null else schedules.fetch(api, id)
            }
        }
        callScreener = CallScreener(
            CallPolicyStore(filesDir),
            AndroidContactBook(this),
            AndroidEmergencyNumbers(),
            AndroidCallRole(this),
            WallClock,
            ReturnWindowStore(filesDir),
        )
        val antiTheftHttp = AntiTheftHttp(http)
        antiTheftNetwork = object : AntiTheftNetwork {
            override suspend fun status(): AntiTheftReply = withContext(Dispatchers.IO) {
                val api = enrolment.sendingApi()
                val id = deviceId()
                if (api == null || id == null) AntiTheftReply.Failed else antiTheftHttp.status(api, id)
            }

            override suspend fun activate(): AntiTheftReply = withContext(Dispatchers.IO) {
                val api = enrolment.sendingApi()
                val id = deviceId()
                if (api == null || id == null) AntiTheftReply.Failed else antiTheftHttp.activate(api, id)
            }
        }
        alerts =AlertEngine(
            clock = WallClock,
            zone = SystemZone,
            lastFix = LastFix { lastFix },
            sms = AndroidSmsSender(this, WallClock),
            dialer = AndroidDialer(this, WallClock),
            pause = ClockPause,
            api = HttpAlertsApi(AlertsHttp(http), enrolment::sendingApi, ::deviceId),
            store = AlertStore(filesDir),
            scope = scope,
            endAlarm = AndroidEndAlarm(this),
            guard = object : AlertCallGuard {
                override fun allow(number: String) = callScreener.allowAlertCall(number)

                override fun clear() = callScreener.clearAlertCall()
            },
        )
        connectivity.onAvailable { scope.launch { alerts.networkAvailable() } }
        val callPolicy = CallPolicyHttp(http)
        callPolicies = CallPolicies(callScreener) {
            withContext(Dispatchers.IO) {
                val api = enrolment.sendingApi()
                val id = deviceId()
                if (api == null || id == null) null else callPolicy.fetch(api, id)
            }
        }
        antiTheftTracking = AntiTheftTracking(
            AntiTheftStore(filesDir),
            {
                withContext(Dispatchers.IO) {
                    val api = enrolment.sendingApi()
                    val id = deviceId()
                    if (api == null || id == null) null else antiTheftHttp.fetch(api, id)
                }
            },
            scope,
        )
    }

    /** Enrolment changed (#28): send and connect now instead of waiting for the next trigger. */
    fun enrolmentChanged() {
        sender.wake()
        commands.connectNow()
    }
}
