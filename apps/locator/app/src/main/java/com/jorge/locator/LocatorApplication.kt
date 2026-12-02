package com.jorge.locator

import android.app.Application
import com.jorge.locator.enrolment.AndroidKeyStoreDeviceKey
import com.jorge.locator.enrolment.Enrolment
import com.jorge.locator.enrolment.mutualTlsHttp
import com.jorge.locator.location.WallClock
import com.jorge.locator.queue.DeviceIdStore
import com.jorge.locator.queue.OfflineQueue
import com.jorge.locator.queue.QueueSender
import com.jorge.locator.queue.TelemetryClient
import com.jorge.locator.service.AndroidConnectivity
import com.jorge.locator.service.deviceName
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import java.io.File

/** Holds the single offline queue, sender and enrolment of the process. */
class LocatorApplication : Application() {
    lateinit var queue: OfflineQueue
        private set
    lateinit var sender: QueueSender
        private set
    lateinit var enrolment: Enrolment
        private set
    private lateinit var deviceIds: DeviceIdStore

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
        sender = QueueSender(
            queue,
            TelemetryClient(mutualTlsHttp(enrolment::tlsIdentity)),
            deviceIds,
            enrolment::sendingApi,
            AndroidConnectivity(this),
            WallClock,
            scope,
        )
        sender.start()
    }
}
