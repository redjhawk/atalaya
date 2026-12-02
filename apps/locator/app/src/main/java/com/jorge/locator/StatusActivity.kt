package com.jorge.locator

import android.app.Activity
import android.graphics.Typeface
import android.os.Bundle
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import com.jorge.locator.status.AndroidPermissionState
import com.jorge.locator.status.EnrolmentInfo
import com.jorge.locator.status.StatusScreen
import com.jorge.locator.status.readAppInfo

/** Read-only status screen: app identity, permission state, connection and enrolment. No actions. */
class StatusActivity : Activity() {
    private lateinit var screen: StatusScreen
    private lateinit var list: LinearLayout

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val app = application as LocatorApplication
        screen = StatusScreen(
            readAppInfo(),
            AndroidPermissionState(this),
            app.queue,
            enrolment = { EnrolmentInfo(app.enrolment.state(), app.deviceId(), app.enrolment.api()) },
            channel = { app.commands.state },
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
        render()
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
