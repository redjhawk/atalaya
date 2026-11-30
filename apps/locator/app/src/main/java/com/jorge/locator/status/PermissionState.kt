package com.jorge.locator.status

interface PermissionState {
    fun isGranted(permission: String): Boolean
}
