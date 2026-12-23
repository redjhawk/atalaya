package com.jorge.locator.contacts

import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json

const val MAX_ENTRIES = 5000
const val MAX_NAME = 100

/** One contact of the agenda as read: its visible name and its numbers as written. */
data class RawContact(val name: String?, val numbers: List<String>)

/** One entry of the photo sent to the server. */
@Serializable
data class Entry(val name: String, val number: String)

@Serializable
private data class Photo(val contacts: List<Entry>)

/** The entries to send for [contacts], numbers read in [region]. */
fun buildPhoto(contacts: List<RawContact>, region: String): List<Entry> =
    contacts.flatMap { contact ->
        val name = contact.name?.trim().orEmpty()
        contact.numbers.mapNotNull { raw ->
            normalizeE164(raw, region)?.let { number -> Entry(cutName(name.ifEmpty { number }), number) }
        }
    }
        .distinct()
        .sortedWith(compareBy<Entry> { it.name }.thenBy { it.number })
        .take(MAX_ENTRIES)

/** `{"contacts":[{"name":..,"number":..}]}`. */
fun encodePhoto(entries: List<Entry>): String = Json.encodeToString(Photo(entries))

/** The first [MAX_NAME] code points of [name]. */
private fun cutName(name: String): String =
    if (name.codePointCount(0, name.length) <= MAX_NAME) name else name.substring(0, name.offsetByCodePoints(0, MAX_NAME))
