package com.jorge.locator.contacts

const val MAX_ENTRIES = 5000
const val MAX_NAME = 100

/** One contact of the agenda as read: its visible name and its numbers as written. */
data class RawContact(val name: String?, val numbers: List<String>)

/** One entry of the photo sent to the server. */
data class Entry(val name: String, val number: String)

/** The entries to send for [contacts], numbers read in [region]. */
@Suppress("UNUSED_PARAMETER")
fun buildPhoto(contacts: List<RawContact>, region: String): List<Entry> = emptyList()

/** `{"contacts":[{"name":..,"number":..}]}`. */
@Suppress("UNUSED_PARAMETER")
fun encodePhoto(entries: List<Entry>): String = ""
