package com.jorge.locator.status

import android.content.Context
import android.content.pm.PackageInfo
import android.content.pm.PackageManager
import android.os.Build

data class AppInfo(val name: String, val version: String)

fun Context.readAppInfo(): AppInfo =
    AppInfo(name = applicationInfo.loadLabel(packageManager).toString(), version = packageInfo().versionName ?: "")

private fun Context.packageInfo(): PackageInfo =
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
        packageManager.getPackageInfo(packageName, PackageManager.PackageInfoFlags.of(0))
    } else {
        @Suppress("DEPRECATION")
        packageManager.getPackageInfo(packageName, 0)
    }
