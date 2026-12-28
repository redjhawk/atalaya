package com.jorge.locator

import android.app.Activity
import android.graphics.Typeface
import android.os.Bundle
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import com.jorge.locator.antitheft.AntiTheft
import com.jorge.locator.status.AndroidPermissionState
import com.jorge.locator.status.AntiTheftButton
import com.jorge.locator.status.AntiTheftSection
import com.jorge.locator.status.EnrolmentInfo
import com.jorge.locator.status.StatusScreen
import com.jorge.locator.status.presentAntiTheft
import com.jorge.locator.status.readAppInfo
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import java.time.ZoneId

/**
 * Status screen: app identity, permission state, connection and enrolment as read-only text. Its only action is the
 * «Modo antirrobo» button (activate, or retry the query).
 */
class StatusActivity : Activity() {
    private lateinit var screen: StatusScreen
    private lateinit var list: LinearLayout
    private lateinit var scope: CoroutineScope
    private lateinit var antiTheft: AntiTheft

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val app = application as LocatorApplication
        scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
        antiTheft = AntiTheft(app.antiTheftNetwork, scope, ::render)
        screen = StatusScreen(
            readAppInfo(),
            AndroidPermissionState(this),
            app.queue,
            enrolment = { EnrolmentInfo(app.enrolment.state(), app.deviceId(), app.enrolment.api()) },
            channel = { app.commands.state },
            antiTheft = { antiTheft.view },
        )
        val padding = (16 * resources.displayMetrics.density).toInt()
        list = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(padding, padding, padding, padding)
        }
        setContentView(ScrollView(this).apply { addView(list) })
        screen.shown()
        render()
    }

    override fun onResume() {
        super.onResume()
        screen.returnedToForeground()
        antiTheft.refresh()
        render()
    }

    override fun onDestroy() {
        scope.cancel()
        super.onDestroy()
    }

    private fun render() {
        val content = screen.content ?: return
        list.removeAllViews()
        addText(content.appName, sizeSp = 22f)
        addText(content.versionText)
        content.sections.forEach { section ->
            addText(section.title, bold = true)
            section.rows.forEach { addText(it.text) }
        }
        // The anti-theft section changes with each reply, between snapshots of the rest of the screen.
        addAntiTheft(presentAntiTheft(antiTheft.view, ZoneId.systemDefault()))
    }

    private fun addAntiTheft(section: AntiTheftSection) {
        addText(section.title, bold = true)
        addText(section.line)
        section.notice?.let { addText(it) }
        val button = section.button ?: return
        list.addView(
            Button(this).apply {
                text = button.label
                isEnabled = true
                setOnClickListener {
                    when (button) {
                        AntiTheftButton.ACTIVATE -> antiTheft.activate()
                        AntiTheftButton.RETRY -> antiTheft.refresh()
                    }
                }
            },
        )
    }

    private fun addText(value: String, sizeSp: Float? = null, bold: Boolean = false) {
        list.addView(
            TextView(this).apply {
                text = value
                sizeSp?.let { textSize = it }
                if (bold) setTypeface(typeface, Typeface.BOLD)
                isClickable = false
                isFocusable = false
            },
        )
    }
}
