package com.jorge.locator

import org.junit.Assert.assertEquals
import org.junit.Test
import org.w3c.dom.Element
import java.io.File
import javax.xml.parsers.DocumentBuilderFactory

private const val NS = "http://schemas.android.com/apk/res/android"
private const val MERGED = "build/intermediates/merged_manifests/debug/processDebugManifest/AndroidManifest.xml"
private const val HOME = "android.intent.category.HOME"
private const val DEFAULT = "android.intent.category.DEFAULT"
private const val MAIN = "android.intent.action.MAIN"

private fun parseXml(xml: String): Element = DocumentBuilderFactory.newInstance()
    .apply { isNamespaceAware = true }
    .newDocumentBuilder()
    .parse(xml.byteInputStream())
    .documentElement

private fun Element.children(tag: String): List<Element> =
    getElementsByTagName(tag).let { nodes -> (0 until nodes.length).map { nodes.item(it) as Element } }

private fun Element.attr(name: String): String = getAttributeNS(NS, name)

private fun Element.categories(): Set<String> = children("category").map { it.attr("name") }.toSet()

/** Violations of contract agent-kiosk-hardening 2 (the `KioskHome` alias); empty means accepted. */
fun kioskHomeViolations(xml: String): List<String> {
    val aliases = parseXml(xml).children("activity-alias").filter { it.attr("name").endsWith(".kiosk.KioskHome") }
    val alias = aliases.singleOrNull() ?: return listOf("expected one KioskHome alias, found ${aliases.size}")
    val filters = alias.children("intent-filter")
    val filter = filters.singleOrNull()
    return listOfNotNull(
        "target".takeUnless { alias.attr("targetActivity").endsWith(".kiosk.ClockLockActivity") },
        "exported".takeUnless { alias.attr("exported") == "true" },
        "enabled".takeUnless { alias.attr("enabled") == "true" },
        "permission".takeIf { alias.attr("permission").isNotEmpty() },
        "intent-filter count".takeUnless { filters.size == 1 },
        "action".takeUnless { filter?.children("action")?.map { it.attr("name") } == listOf(MAIN) },
        "categories".takeUnless { filter?.categories() == setOf(HOME, DEFAULT) },
    )
}

class KioskHomeManifestTest {
    private fun mergedXml(): String {
        val file = File(MERGED)
        if (!file.isFile) throw AssertionError("merged manifest not found: ${file.path}")
        return file.readText()
    }

    private fun fixture(
        exported: String = "true",
        enabled: String = "true",
        target: String = ".kiosk.ClockLockActivity",
        categories: List<String> = listOf(HOME, DEFAULT),
    ): String = buildString {
        append("""<manifest xmlns:android="$NS" package="com.jorge.locator"><application>""")
        append("""<activity android:name=".kiosk.ClockLockActivity" android:exported="false" />""")
        append(
            """<activity-alias android:name=".kiosk.KioskHome" android:targetActivity="$target" """ +
                """android:exported="$exported" android:enabled="$enabled">""",
        )
        append("""<intent-filter><action android:name="$MAIN" />""")
        categories.forEach { append("""<category android:name="$it" />""") }
        append("</intent-filter></activity-alias></application></manifest>")
    }

    @Test
    fun `TC-516 the merged manifest declares the KioskHome alias of the contract`() {
        val xml = mergedXml()
        val names = parseXml(xml).children("activity-alias").map { it.attr("name") }

        assertEquals(
            listOf("com.jorge.locator.kiosk.KioskHome") to emptyList<String>(),
            names to kioskHomeViolations(xml),
        )
    }

    @Test
    fun `TC-517 ClockLockActivity is unchanged and is not itself a home candidate`() {
        val activity = parseXml(mergedXml()).children("activity")
            .firstOrNull { it.attr("name").endsWith(".kiosk.ClockLockActivity") }
        val seen = activity?.let {
            listOf(
                it.attr("exported"),
                it.attr("launchMode"),
                it.attr("excludeFromRecents"),
                it.children("intent-filter").any { f -> HOME in f.categories() }.toString(),
            )
        }

        assertEquals(listOf("false", "singleInstance", "true", "false"), seen)
    }

    @Test
    fun `TC-518 only the alias declares HOME, with one filter, and permissions are unchanged`() {
        val xml = mergedXml()
        val root = parseXml(xml)
        val components = listOf("activity", "activity-alias", "service", "receiver").flatMap { root.children(it) }
        val homes = components.filter { c -> c.children("intent-filter").any { HOME in it.categories() } }
        val aliasFilters = root.children("activity-alias")
            .filter { it.attr("name").endsWith(".kiosk.KioskHome") }
            .map { it.children("intent-filter").size }

        assertEquals(
            listOf<Any>(listOf("com.jorge.locator.kiosk.KioskHome"), listOf(1), ALLOWED_PERMISSIONS.toSet()),
            listOf<Any>(homes.map { it.attr("name") }, aliasFilters, declaredPermissions(xml)),
        )
    }

    @Test
    fun `TC-519 the checker rejects a wrong alias and accepts the real manifest`() {
        val wrong = listOf(
            fixture(exported = "false"),
            fixture(enabled = "false"),
            fixture(categories = listOf(HOME)),
            fixture(categories = listOf(DEFAULT)),
            fixture(target = ".MainActivity"),
        )

        assertEquals(
            listOf(List(wrong.size) { true }, true, true),
            listOf(
                wrong.map { kioskHomeViolations(it).isNotEmpty() },
                kioskHomeViolations(fixture()).isEmpty(),
                kioskHomeViolations(mergedXml()).isEmpty(),
            ),
        )
    }

    @Test
    fun `TC-520 the kiosk activity the agent starts exists and the alias is manifest-only`() {
        val activity = runCatching { Class.forName("com.jorge.locator.kiosk.ClockLockActivity") }.isSuccess
        val aliasClass = runCatching { Class.forName("com.jorge.locator.kiosk.KioskHome") }.isSuccess
        val declared = parseXml(mergedXml()).children("activity-alias")
            .any { it.attr("name") == "com.jorge.locator.kiosk.KioskHome" }

        assertEquals(listOf(true, false, true), listOf(activity, aliasClass, declared))
    }
}
