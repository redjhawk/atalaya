package com.jorge.locator.location

import com.jorge.locator.FakeLocationSource
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.delay
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File
import java.nio.file.Files
import java.nio.file.NoSuchFileException
import java.util.concurrent.atomic.AtomicBoolean

class LastFixCacheTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private fun withFix() = FakeLocationSource(highAccuracy = { delay(5_000); HI })

    private fun withoutFix() = FakeLocationSource(highAccuracy = { awaitCancellation() })

    @Test
    fun `TC-045 a fix is cached as last json with exactly the five fields`() = runTest {
        val dir = tmp.newFolder("files")

        runOneShot(withFix(), dir)

        assertEquals(json(HI_FIX_JSON), readCache(dir))
    }

    @Test
    fun `TC-046 a fallback fix replaces a cached no fix`() = runTest {
        val dir = tmp.newFolder("files")
        File(dir, "last.json").writeText(NO_FIX_JSON)
        val source = FakeLocationSource(highAccuracy = { awaitCancellation() }, network = { delay(10_000); NET })

        runOneShot(source, dir)

        assertEquals(json("""{"lat":3.5,"lon":4.5,"acc":150.0,"ts":1000000010000,"prov":"network"}"""), readCache(dir))
    }

    @Test
    fun `TC-047 no fix replaces a longer cached fix entirely`() = runTest {
        val dir = tmp.newFolder("files")
        File(dir, "last.json").writeText(HI_FIX_JSON)

        runOneShot(withoutFix(), dir)

        assertEquals(NO_FIX_JSON, File(dir, "last.json").readText())
    }

    @Test
    fun `TC-048 a concurrent reader only ever sees a whole fix or a whole no fix`() = runTest {
        val dir = tmp.newFolder("files")
        val path = File(dir, "last.json").toPath()
        val allowed = setOf(json(HI_FIX_JSON), json(NO_FIX_JSON))
        val bad = mutableListOf<String>()
        val running = AtomicBoolean(true)
        val reader = Thread {
            var seen = false
            while (running.get()) {
                val text = try {
                    String(Files.readAllBytes(path), Charsets.UTF_8).also { seen = true }
                } catch (e: NoSuchFileException) {
                    if (seen) "<missing>" else continue
                }
                val parsed = runCatching { json(text) }.getOrNull()
                if (parsed !in allowed) synchronized(bad) { bad += text }
            }
        }
        reader.start()

        val written = (1..200).map { i ->
            val source = if (i % 2 == 1) withFix() else FakeLocationSource(highAccuracy = { null }, network = { null })
            runOneShot(source, dir)
            readCache(dir)
        }
        running.set(false)
        reader.join()

        val expected = (1..200).map { i -> if (i % 2 == 1) json(HI_FIX_JSON) else json(NO_FIX_JSON) }
        assertEquals(Pair(expected, emptyList<String>()), Pair(written, synchronized(bad) { bad.toList() }))
    }

    @Test
    fun `TC-049 an unwritable cache keeps the report and the previous content`() = runTest {
        val dir = tmp.newFolder("files")
        File(dir, "last.json").writeText(NO_FIX_JSON)
        dir.setWritable(false)
        try {
            val seen = runOneShot(withFix(), dir)

            assertEquals(
                Pair(HI_FIX, NO_FIX_JSON),
                Pair(seen.report?.fix, File(dir, "last.json").readText()),
            )
        } finally {
            dir.setWritable(true)
        }
    }

    @Test
    fun `TC-050 a files directory that is a regular file still gives a report without fix`() = runTest {
        val notADir = tmp.newFile("files")

        val seen = runOneShot(withoutFix(), notADir)

        assertEquals(Triple(1_000_000_030_000L, true, null), Triple(seen.atMs, seen.report != null, seen.report?.fix))
    }

    @Test
    fun `TC-051 the cache is written only to last json in the given files directory`() = runTest {
        val dir = tmp.newFolder("files")

        runOneShot(withFix(), dir)

        val files = tmp.root.walk().filter { it.isFile }.map { it.relativeTo(tmp.root).path }.toSet()
        assertEquals(setOf("files${File.separator}last.json"), files)
    }
}
