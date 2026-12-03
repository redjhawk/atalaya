package com.jorge.locator.queue

import com.jorge.locator.location.Clock
import com.jorge.locator.location.Fix
import com.jorge.locator.location.Report
import kotlinx.serialization.encodeToString
import java.io.File
import java.io.IOException
import java.util.TreeSet
import java.util.UUID

/** Persistent queue of fixes and samples waiting to be sent. */
class OfflineQueue(private val dir: File, private val clock: Clock) : QueueStatus {
    private class Entry(val seq: Long, val ts: Long, val id: String, val file: File, val fix: QueuedFix?, val sample: QueuedSample?)

    private val order = compareBy<Entry>({ it.ts }, { it.seq })
    private val fixes = TreeSet(order)
    private val samples = TreeSet(order)
    private val byId = HashMap<String, Entry>()
    private val queueDir = File(dir, "queue")
    private val lastSentFile = File(dir, "last-sent")
    private var nextSeq = 0L

    init {
        load()
    }

    @Synchronized
    fun add(report: Report) {
        val firstNew = nextSeq
        try {
            report.fix?.let { fix ->
                val id = newId()
                store(QueuedFix(id, fix.lat, fix.lon, fix.acc, fix.ts, fix.prov))
            }
            val s = report.sample
            store(
                QueuedSample(
                    newId(),
                    s.ts,
                    WireBattery(s.battery.level, s.battery.charging),
                    WireNetwork(s.network.type, s.network.signal),
                    s.tracking?.let { WireTracking(it.state, it.since) },
                ),
            )
        } catch (e: IOException) {
            // Elements not saved are not queued.
        } catch (e: SecurityException) {
            // Same as above.
        }
        dropOld(firstNew)
    }

    /** Queues a tracking point: a fix without sample. */
    @Synchronized
    fun add(fix: Fix) {
        val firstNew = nextSeq
        try {
            store(QueuedFix(newId(), fix.lat, fix.lon, fix.acc, fix.ts, fix.prov))
        } catch (e: IOException) {
            // A point not saved is not queued.
        } catch (e: SecurityException) {
            // Same as above.
        }
        dropOld(firstNew)
    }

    /** Drops expired elements, then the oldest ones queued before [firstNew] while over the size limit. */
    private fun dropOld(firstNew: Long) {
        dropExpired()
        while (count() > MAX_ELEMENTS) {
            val oldest = (fixes + samples).filter { it.seq < firstNew }.minWithOrNull(order) ?: break
            drop(oldest)
        }
    }

    @Synchronized
    fun nextBatch(exclude: Set<String>): Batch? {
        dropExpired()
        val f = fixes.asSequence().filter { it.id !in exclude }.take(MAX_BATCH_ITEMS).mapNotNull { it.fix }.toList()
        val s = samples.asSequence().filter { it.id !in exclude }.take(MAX_BATCH_ITEMS).mapNotNull { it.sample }.toList()
        return if (f.isEmpty() && s.isEmpty()) null else Batch(f, s)
    }

    @Synchronized
    fun remove(fixIds: Collection<String>, sampleIds: Collection<String>) {
        fixIds.mapNotNull { byId[it]?.takeIf { e -> e.fix != null } }.forEach(::drop)
        sampleIds.mapNotNull { byId[it]?.takeIf { e -> e.sample != null } }.forEach(::drop)
    }

    @Synchronized
    fun markConfirmed(atMs: Long) {
        try {
            writeAtomically(lastSentFile, atMs.toString())
        } catch (e: IOException) {
            // The status screen keeps the previous value.
        }
    }

    @Synchronized
    override fun count(): Int = fixes.size + samples.size

    @Synchronized
    override fun lastConfirmedMs(): Long? = try {
        lastSentFile.takeIf { it.exists() }?.readText()?.trim()?.toLongOrNull()
    } catch (e: IOException) {
        null
    }

    private fun newId() = UUID.randomUUID().toString()

    private fun store(fix: QueuedFix) {
        val seq = nextSeq++
        val file = File(queueDir, "%019d-f.json".format(seq))
        writeAtomically(file, WireJson.encodeToString(fix))
        insert(Entry(seq, fix.ts, fix.id, file, fix, null))
    }

    private fun store(sample: QueuedSample) {
        val seq = nextSeq++
        val file = File(queueDir, "%019d-s.json".format(seq))
        writeAtomically(file, WireJson.encodeToString(sample))
        insert(Entry(seq, sample.ts, sample.id, file, null, sample))
    }

    private fun insert(entry: Entry) {
        (if (entry.fix != null) fixes else samples).add(entry)
        byId[entry.id] = entry
    }

    private fun drop(entry: Entry) {
        (if (entry.fix != null) fixes else samples).remove(entry)
        byId.remove(entry.id)
        entry.file.delete()
    }

    private fun dropExpired() {
        val now = clock.nowMs()
        (fixes + samples).filter { now - it.ts > MAX_AGE_MS }.forEach(::drop)
    }

    private fun load() {
        queueDir.mkdirs()
        val files = queueDir.listFiles().orEmpty()
        for (file in files) {
            val entry = runCatching { read(file) }.getOrNull()
            if (entry == null) {
                file.delete()
            } else {
                insert(entry)
                nextSeq = maxOf(nextSeq, entry.seq + 1)
            }
        }
    }

    private fun read(file: File): Entry? {
        val match = FILE_NAME.matchEntire(file.name) ?: return null
        val seq = match.groupValues[1].toLong()
        val text = file.readText()
        return if (match.groupValues[2] == "f") {
            val fix = WireJson.decodeFromString<QueuedFix>(text)
            Entry(seq, fix.ts, fix.id, file, fix, null)
        } else {
            val sample = WireJson.decodeFromString<QueuedSample>(text)
            Entry(seq, sample.ts, sample.id, file, null, sample)
        }
    }

    companion object {
        const val MAX_ELEMENTS = 5000
        const val MAX_AGE_MS = 604_800_000L
        const val MAX_BATCH_ITEMS = 500
        private val FILE_NAME = Regex("""(\d{19})-([fs])\.json""")
    }
}
