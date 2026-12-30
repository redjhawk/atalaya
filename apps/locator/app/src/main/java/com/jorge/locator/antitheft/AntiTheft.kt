package com.jorge.locator.antitheft

import com.jorge.locator.status.AntiTheftView
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * State holder of the «Modo antirrobo» section: one request at a time, touched only on the main thread. A failure is
 * shown once and never retried or stored; only a new tap or refresh sends again.
 */
class AntiTheft(
    private val network: AntiTheftNetwork,
    private val scope: CoroutineScope,
    private val onChange: () -> Unit,
) {
    var view: AntiTheftView = AntiTheftView.Consulting
        private set

    private var busy = false

    fun refresh() {
        if (busy) return
        start(AntiTheftView.Consulting) {
            when (val reply = network.status()) {
                is AntiTheftReply.Active -> AntiTheftView.Active(reply.endsAtMs)
                AntiTheftReply.Inactive -> AntiTheftView.Inactive()
                AntiTheftReply.Failed -> AntiTheftView.QueryFailed
            }
        }
    }

    fun activate() {
        if (busy || view !is AntiTheftView.Inactive) return
        start(AntiTheftView.Activating) {
            when (val reply = network.activate()) {
                is AntiTheftReply.Active -> AntiTheftView.Active(reply.endsAtMs)
                AntiTheftReply.Inactive, AntiTheftReply.Failed -> AntiTheftView.Inactive(failed = true)
            }
        }
    }

    private fun start(pending: AntiTheftView, request: suspend () -> AntiTheftView) {
        busy = true
        show(pending)
        scope.launch {
            val result = request()
            withContext(Dispatchers.Main) {
                busy = false
                show(result)
            }
        }
    }

    private fun show(next: AntiTheftView) {
        view = next
        onChange()
    }
}
