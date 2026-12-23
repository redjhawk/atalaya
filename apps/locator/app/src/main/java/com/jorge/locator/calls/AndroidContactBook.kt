package com.jorge.locator.calls

import android.Manifest.permission.READ_CONTACTS
import android.content.Context
import android.content.pm.PackageManager
import android.provider.ContactsContract.CommonDataKinds.Phone

/** The agenda numbers, and nothing else of the contacts; read on every call. */
class AndroidContactBook(private val context: Context) : ContactBook {
    override val readable: Boolean
        get() = context.checkSelfPermission(READ_CONTACTS) == PackageManager.PERMISSION_GRANTED

    override fun numbers(): List<String> {
        val cursor = context.contentResolver.query(Phone.CONTENT_URI, arrayOf(Phone.NUMBER), null, null, null)
            ?: return emptyList()
        return cursor.use {
            val column = it.getColumnIndexOrThrow(Phone.NUMBER)
            buildList { while (it.moveToNext()) it.getString(column)?.let(::add) }
        }
    }
}
