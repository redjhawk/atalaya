package com.jorge.locator

import android.app.Application
import com.jorge.locator.location.WallClock
import com.jorge.locator.queue.DeviceIdStore
import com.jorge.locator.queue.OfflineQueue
import com.jorge.locator.queue.QueueSender
import com.jorge.locator.queue.TelemetryClient
import com.jorge.locator.service.AndroidConnectivity
import com.jorge.locator.service.UnprovisionedDeviceApi
import com.jorge.locator.service.deviceName
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob

/** Holds the single offline queue and sender of the process. */
class LocatorApplication : Application() {
    lateinit var queue: OfflineQueue
        private set
    lateinit var sender: QueueSender
        private set

    override fun onCreate() {
        super.onCreate()
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
        queue = OfflineQueue(filesDir, WallClock)
        sender = QueueSender(
            queue,
            TelemetryClient(TelemetryClient.defaultHttp()),
            DeviceIdStore(filesDir) { deviceName() },
            UnprovisionedDeviceApi,
            AndroidConnectivity(this),
            WallClock,
            scope,
        )
        sender.start()
    }
}
