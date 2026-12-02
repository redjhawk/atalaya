package com.jorge.locator.service

import android.content.Context
import android.os.Build
import android.provider.Settings

/** The device name the owner set, else the model, else empty. */
fun Context.deviceName(): String =
    Settings.Global.getString(contentResolver, Settings.Global.DEVICE_NAME)?.takeIf { it.isNotBlank() }
        ?: Build.MODEL
        ?: ""
