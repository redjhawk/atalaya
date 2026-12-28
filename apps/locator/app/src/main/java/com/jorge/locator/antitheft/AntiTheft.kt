package com.jorge.locator.antitheft

import com.jorge.locator.status.AntiTheftView
import kotlinx.coroutines.CoroutineScope

/** State holder of the «Modo antirrobo» section. Not implemented yet. */
class AntiTheft(
    private val network: AntiTheftNetwork,
    private val scope: CoroutineScope,
    private val onChange: () -> Unit,
) {
    var view: AntiTheftView = AntiTheftView.Consulting
        private set

    fun refresh() {}

    fun activate() {}
}
