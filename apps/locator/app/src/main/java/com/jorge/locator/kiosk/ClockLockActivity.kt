package com.jorge.locator.kiosk

import android.app.Activity
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.WindowInsets
import android.view.WindowInsetsController
import android.widget.TextView
import android.window.OnBackInvokedCallback
import android.window.OnBackInvokedDispatcher
import com.jorge.locator.R
import com.jorge.locator.commands.MainLooperScheduler
import com.jorge.locator.location.WallClock
import com.jorge.locator.service.AndroidBatteryMonitor
import java.lang.ref.WeakReference

/** The clock kiosk: full screen time, date and battery, with no control. */
class ClockLockActivity : Activity() {
    private var refresher: KioskRefresher? = null
    private val ignoreBack = OnBackInvokedCallback { }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_clock_lock)
        window.setDecorFitsSystemWindows(false)
        window.insetsController?.apply {
            hide(WindowInsets.Type.systemBars())
            systemBarsBehavior = WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            onBackInvokedDispatcher.registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT, ignoreBack)
        }
        shown = WeakReference(this)
    }

    override fun onResume() {
        super.onResume()
        inFront = true
        val time = findViewById<TextView>(R.id.kiosk_time)
        val date = findViewById<TextView>(R.id.kiosk_date)
        val battery = findViewById<TextView>(R.id.kiosk_battery)
        refresher = KioskRefresher(WallClock, SystemZone, AndroidBatteryMonitor(this), MainLooperScheduler) {
            time.text = it.time
            date.text = it.date
            battery.text = it.battery
        }.also { it.start() }
    }

    override fun onPause() {
        inFront = false
        refresher?.stop()
        refresher = null
        super.onPause()
    }

    override fun onDestroy() {
        if (shown?.get() === this) shown = null
        super.onDestroy()
    }

    @Deprecated("Back does nothing in the kiosk")
    @Suppress("MissingSuperCall")
    override fun onBackPressed() {
    }

    companion object {
        @Volatile
        var inFront: Boolean = false
            private set

        @Volatile
        private var shown: WeakReference<ClockLockActivity>? = null

        /** The kiosk activity exists, resumed or not. */
        val exists: Boolean
            get() = shown?.get()?.isFinishing == false

        /** Ends the kiosk if it exists; a no-op otherwise. */
        fun finishIfShown() {
            Handler(Looper.getMainLooper()).post { shown?.get()?.finish() }
        }
    }
}
