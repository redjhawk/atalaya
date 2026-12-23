package com.jorge.locator.calls

import android.app.role.RoleManager
import android.content.Context

/** Whether this app holds the call-screening role; read on every call. */
class AndroidCallRole(private val context: Context) : CallRole {
    override fun held(): Boolean =
        context.getSystemService(RoleManager::class.java)?.isRoleHeld(RoleManager.ROLE_CALL_SCREENING) == true
}
