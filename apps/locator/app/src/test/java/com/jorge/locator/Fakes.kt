package com.jorge.locator

import com.jorge.locator.location.Clock
import com.jorge.locator.location.LocationSource
import com.jorge.locator.location.Reading
import com.jorge.locator.status.PermissionState

// Not automated (see testcases.md): TC-017, TC-018, TC-019, TC-020 and TC-021 are the manual device checklist of
// apps/locator/README.md; TC-022 and TC-023 are a README check at review; TC-024 is the Gradle build command itself.

class FakePermissionState(vararg granted: String) : PermissionState {
    val granted: MutableSet<String> = granted.toMutableSet()

    override fun isGranted(permission: String): Boolean = permission in granted
}

class FakeLocationSource(var reading: Reading) : LocationSource {
    override suspend fun read(): Reading = reading
}

class FakeClock(var nowMs: Long) : Clock {
    override fun nowMs(): Long = nowMs
}
