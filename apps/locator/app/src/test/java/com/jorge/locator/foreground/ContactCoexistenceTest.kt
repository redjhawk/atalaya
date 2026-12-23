package com.jorge.locator.foreground

import com.jorge.locator.FakeClock
import com.jorge.locator.FakePermissionState
import com.jorge.locator.contacts.ContactRig
import com.jorge.locator.contacts.FakeContactSource
import com.jorge.locator.contacts.SECOND
import com.jorge.locator.contacts.SYNC_FILE
import com.jorge.locator.contacts.T0
import com.jorge.locator.contacts.contact
import com.jorge.locator.contacts.status
import com.jorge.locator.queue.OfflineQueue
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/** Contact sync leaves tracking, one-shot fixes and the offline queue as they were (FR-LOCCONTACTS-022). */
class ContactCoexistenceTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private enum class SyncState { NONE, IN_FLIGHT, FAILING, NO_PERMISSION }

    /** The service starts, a command asks a fix, and what the service shows and caches after 6 s. */
    private fun service(state: SyncState): List<Any?> {
        var seen: List<Any?> = emptyList()
        runTest {
            val rig = if (state == SyncState.NONE) {
                null
            } else {
                ContactRig(
                    this,
                    tmp.newFolder(),
                    granted = state != SyncState.NO_PERMISSION,
                    source = FakeContactSource(contact("Ana Ejemplo", "600 000 001")),
                )
            }
            try {
                when (state) {
                    SyncState.IN_FLIGHT -> rig?.holdNext = CompletableDeferred()
                    SyncState.FAILING -> repeat(5) { rig?.api?.syncAnswers?.add(status(503)) }
                    else -> Unit
                }
                val service = ServiceHarness(this, tmp.newFolder(), FakePermissionState(*WITH_PERMISSIONS), hiAfter5s())
                rig?.start()
                service.start(BOOT)
                rig?.changed()
                service.requestFix()
                service.at(6_000)
                rig?.networkBack()
                seen = listOf(service.surface.visibleTexts, service.cache() != null, service.tracking.opened.size)
            } finally {
                rig?.close()
            }
        }
        return seen
    }

    @Test
    fun `TC-040 the service behaves the same with a sync in flight, failing or without permission`() {
        val baseline = service(SyncState.NONE)
        val withSync = listOf(SyncState.IN_FLIGHT, SyncState.FAILING, SyncState.NO_PERMISSION).map { service(it) }

        assertEquals(listOf(baseline, baseline, baseline), withSync)
    }

    @Test
    fun `TC-041 a failing contact sync never enters the offline queue`() {
        val dir = tmp.newFolder()
        var result: List<Any> = emptyList()
        runTest {
            val rig = ContactRig(this, dir, source = FakeContactSource(contact("Ana Ejemplo", "600 000 001")))
            try {
                rig.api.syncAnswers += status(503)
                rig.start()
                val whileFailing = OfflineQueue(dir, FakeClock(T0)).count()
                rig.at(30 * SECOND)
                result = listOf(
                    whileFailing,
                    OfflineQueue(dir, FakeClock(T0)).count(),
                    rig.syncBodies.size,
                    dir.walk().filter { it.isFile }.map { it.name }.toList(),
                )
            } finally {
                rig.close()
            }
        }

        assertEquals(listOf<Any>(0, 0, 2, listOf(SYNC_FILE)), result)
    }

    @Test
    fun `TC-042 an agenda that throws does not reach the service and counts as a failed sync`() {
        var result: List<Any?> = emptyList()
        runTest {
            val source = FakeContactSource(contact("Ana Ejemplo", "600 000 001"))
            source.failure = SecurityException("contacts provider denied")
            val rig = ContactRig(this, tmp.newFolder(), source = source)
            try {
                val service = ServiceHarness(this, tmp.newFolder(), FakePermissionState(*WITH_PERMISSIONS), hiAfter5s())
                val thrown = runCatching { rig.start() }.isFailure
                service.start(BOOT)
                service.requestFix()
                service.at(6_000)
                rig.at(30 * SECOND)
                result = listOf(thrown, service.surface.visibleTexts, service.cache() != null, source.reads, rig.syncBodies.size)
            } finally {
                rig.close()
            }
        }

        assertEquals(listOf<Any?>(false, listOf(IDLE), true, 2, 0), result)
    }
}
