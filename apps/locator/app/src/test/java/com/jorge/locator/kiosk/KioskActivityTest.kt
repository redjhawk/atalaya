package com.jorge.locator.kiosk

import org.junit.Assert.assertEquals
import org.junit.Test
import org.w3c.dom.Element
import java.io.File
import javax.xml.parsers.DocumentBuilderFactory

private const val ANDROID_NS = "http://schemas.android.com/apk/res/android"

/** Unit tests run from the app module directory; a missing file fails naming it. */
private fun source(path: String): File =
    listOf(File(path), File("apps/locator/app/$path")).firstOrNull { it.isFile }
        ?: throw AssertionError("file not found: $path")

private const val ACTIVITY = "src/main/java/com/jorge/locator/kiosk/ClockLockActivity.kt"
private const val LAYOUT = "src/main/res/layout/activity_clock_lock.xml"

private fun xml(path: String): Element = DocumentBuilderFactory.newInstance()
    .apply { isNamespaceAware = true }
    .newDocumentBuilder()
    .parse(source(path))
    .documentElement

private fun Element.all(): List<Element> = getElementsByTagName("*").let { nodes ->
    listOf(this) + (0 until nodes.length).map { nodes.item(it) as Element }
}

/** The activity code without comments, so a comment naming a forbidden call does not count. */
private fun activityCode(): String =
    source(ACTIVITY).readText().replace(Regex("/\\*.*?\\*/", RegexOption.DOT_MATCHES_ALL), "").lines()
        .joinToString("\n") { it.substringBefore("//") }

class KioskActivityTest {
    @Test
    fun `TC-031 the activity swallows Back and asks for immersive full screen`() {
        val code = activityCode()
        val needed = listOf(
            "onBackInvokedDispatcher",
            "override fun onBackPressed()",
            "insetsController",
            "systemBars()",
            "BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE",
            "setDecorFitsSystemWindows(false)",
        )

        assertEquals(emptyList<String>(), needed.filterNot { it in code })
    }

    @Test
    fun `TC-033 the layout has only the three texts and no control`() {
        val views = xml(LAYOUT).all()
        val texts = views.filter { it.tagName == "TextView" }.map { it.getAttributeNS(ANDROID_NS, "id") }
        val others = views.map { it.tagName }.filterNot { it == "TextView" || it == "LinearLayout" }
        val interactive = views.filter {
            it.hasAttributeNS(ANDROID_NS, "clickable") || it.hasAttributeNS(ANDROID_NS, "focusable") ||
                it.hasAttributeNS(ANDROID_NS, "onClick")
        }

        assertEquals(
            listOf<Any>(listOf("@+id/kiosk_time", "@+id/kiosk_date", "@+id/kiosk_battery"), emptyList<String>(), 0),
            listOf(texts, others, interactive.size),
        )
    }

    @Test
    fun `TC-037 the kiosk keeps no screen on, blocks no key and uses no lock task`() {
        val code = activityCode()
        val forbidden = listOf(
            "FLAG_KEEP_SCREEN_ON",
            "keepScreenOn",
            "startLockTask",
            "onKeyDown",
            "onKeyUp",
            "onKeyLongPress",
            "dispatchKeyEvent",
        ).filter { it in code } + listOf("keepScreenOn").filter { word ->
            xml(LAYOUT).all().any { it.hasAttributeNS(ANDROID_NS, word) }
        }

        assertEquals(emptyList<String>(), forbidden)
    }

    @Test
    fun `TC-039 the kiosk neither wakes the screen nor touches the lock screen`() {
        val code = activityCode()
        val forbidden = listOf(
            "FLAG_TURN_SCREEN_ON",
            "setTurnScreenOn",
            "FLAG_SHOW_WHEN_LOCKED",
            "setShowWhenLocked",
            "requestDismissKeyguard",
            "FLAG_DISMISS_KEYGUARD",
            "WakeLock",
        ).filter { it in code }

        assertEquals(emptyList<String>(), forbidden)
    }
}
