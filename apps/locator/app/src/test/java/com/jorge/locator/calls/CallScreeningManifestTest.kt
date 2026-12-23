package com.jorge.locator.calls

import org.junit.Assert.assertEquals
import org.junit.Test
import org.w3c.dom.Element
import java.io.File
import javax.xml.parsers.DocumentBuilderFactory

private const val ANDROID_NS = "http://schemas.android.com/apk/res/android"
private const val MERGED_MANIFEST =
    "build/intermediates/merged_manifests/debug/processDebugManifest/AndroidManifest.xml"

/** The call-screening service declaration (FR-CALLSCREEN-024). */
class CallScreeningManifestTest {
    private fun root(): Element {
        val file = File(MERGED_MANIFEST)
        if (!file.isFile) throw AssertionError("merged manifest not found: ${file.path}")
        return DocumentBuilderFactory.newInstance().apply { isNamespaceAware = true }
            .newDocumentBuilder().parse(file).documentElement
    }

    private fun Element.elements(tag: String): List<Element> =
        getElementsByTagName(tag).let { nodes -> (0 until nodes.length).map { nodes.item(it) as Element } }

    private fun Element.androidAttr(name: String): String = getAttributeNS(ANDROID_NS, name)

    @Test
    fun `TC-049 the screening service is bindable only by the system, exported, with the role intent filter`() {
        val service = root().elements("service")
            .firstOrNull { it.androidAttr("name").endsWith(".calls.LocatorCallScreeningService") }
        val shape = service?.let { s ->
            listOf(
                s.androidAttr("permission"),
                s.androidAttr("exported"),
                s.elements("action").map { it.androidAttr("name") },
            )
        }

        assertEquals(
            listOf("android.permission.BIND_SCREENING_SERVICE", "true", listOf("android.telecom.CallScreeningService")),
            shape,
        )
    }

    @Test
    fun `TC-049 no receiver or provider is declared for calls`() {
        val root = root()
        val forCalls = (root.elements("receiver") + root.elements("provider"))
            .map { it.androidAttr("name") }
            .filter { ".calls." in it }
        val screeningServices = root.elements("service").count { s ->
            s.elements("action").any { it.androidAttr("name") == "android.telecom.CallScreeningService" }
        }

        assertEquals(emptyList<String>() to 1, forCalls to screeningServices)
    }
}
