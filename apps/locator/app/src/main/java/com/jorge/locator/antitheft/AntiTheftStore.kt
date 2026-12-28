package com.jorge.locator.antitheft

import java.io.File

/** The known anti-theft state saved in `anti-theft.json` under [dir]. */
class AntiTheftStore(private val dir: File) {
    fun load(): AntiTheftState = AntiTheftState.NONE

    fun save(state: AntiTheftState) = Unit
}
