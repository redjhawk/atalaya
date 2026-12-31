package com.jorge.locator.service

import com.jorge.locator.tracking.RequestKind
import org.junit.Assert.assertEquals
import org.junit.Test

/** The platform provider and quality of each request kind (FR-ATTRACK-029). */
class PlatformProviderMappingTest {
    @Test
    fun `TC-057 a GPS request goes to the gps provider with high accuracy`() {
        // android.location.LocationRequest.QUALITY_HIGH_ACCURACY is 100.
        assertEquals("gps" to 100, platformProviderOf(RequestKind.GPS) to platformQualityOf(RequestKind.GPS))
    }

    @Test
    fun `TC-059 every other kind keeps the network provider with balanced power`() {
        // android.location.LocationRequest.QUALITY_BALANCED_POWER_ACCURACY is 102.
        val others = listOf(RequestKind.BALANCED, RequestKind.NETWORK, RequestKind.HIGH)

        assertEquals(
            List(3) { "network" to 102 },
            others.map { platformProviderOf(it) to platformQualityOf(it) },
        )
    }
}
