package com.jorge.locator.contacts

import android.content.Context
import android.database.ContentObserver
import android.os.Handler
import android.os.Looper
import android.provider.ContactsContract
import android.provider.ContactsContract.CommonDataKinds.Phone

/** The agenda's names and numbers, and nothing else of the contacts. Blocking; a null cursor is a failure. */
class AndroidContactSource(private val context: Context) : ContactSource {
    override fun read(): List<RawContact> {
        val columns = arrayOf(Phone.CONTACT_ID, Phone.DISPLAY_NAME, Phone.NUMBER)
        val cursor = context.contentResolver.query(Phone.CONTENT_URI, columns, null, null, null)
            ?: throw IllegalStateException("contacts unavailable")
        val names = mutableMapOf<Long, String?>()
        val numbers = mutableMapOf<Long, MutableList<String>>()
        cursor.use {
            val id = it.getColumnIndexOrThrow(Phone.CONTACT_ID)
            val name = it.getColumnIndexOrThrow(Phone.DISPLAY_NAME)
            val number = it.getColumnIndexOrThrow(Phone.NUMBER)
            while (it.moveToNext()) {
                val contact = it.getLong(id)
                names.putIfAbsent(contact, it.getString(name))
                it.getString(number)?.let { raw -> numbers.getOrPut(contact) { mutableListOf() } += raw }
            }
        }
        return names.map { (contact, name) -> RawContact(name, numbers[contact].orEmpty()) }
    }
}

/** Calls [listener] whenever the contacts tree changes, while registered. */
class ContactObserver(private val context: Context, private val listener: () -> Unit) :
    ContentObserver(Handler(Looper.getMainLooper())) {
    override fun onChange(selfChange: Boolean) = listener()

    fun register() =
        context.contentResolver.registerContentObserver(ContactsContract.Contacts.CONTENT_URI, true, this)

    fun unregister() = context.contentResolver.unregisterContentObserver(this)
}
