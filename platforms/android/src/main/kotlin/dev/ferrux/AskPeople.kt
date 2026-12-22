package dev.ferrux

import android.Manifest
import android.app.Activity
import android.content.ContentResolver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.ContactsContract
import android.provider.ContactsPickerSessionContract
import androidx.activity.ComponentActivity
import androidx.activity.result.contract.ActivityResultContracts

/** The contact picker and contact card. */
internal fun peopleAsk(request: AskRequest): AskScreen? = when (request) {
    is AskRequest.PickContact -> { session, activity -> pickContact(session, activity) }
    is AskRequest.ShowContact -> { session, activity -> showContact(request.contact, session, activity) }
    else -> null
}

private fun pickContact(session: AskSession, activity: ComponentActivity) {
    val context = activity.applicationContext
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.CINNAMON_BUN) {
        val intent = Intent(ContactsPickerSessionContract.ACTION_PICK_CONTACTS).apply {
            putStringArrayListExtra(
                ContactsPickerSessionContract.EXTRA_PICK_CONTACTS_REQUESTED_DATA_FIELDS,
                arrayListOf(
                    ContactsContract.CommonDataKinds.StructuredName.CONTENT_ITEM_TYPE,
                    ContactsContract.CommonDataKinds.Phone.CONTENT_ITEM_TYPE,
                    ContactsContract.CommonDataKinds.StructuredPostal.CONTENT_ITEM_TYPE,
                ),
            )
            putExtra(ContactsPickerSessionContract.EXTRA_PICK_CONTACTS_SELECTION_LIMIT, 1)
        }
        session.launch(ActivityResultContracts.StartActivityForResult(), intent) { result ->
            if (result.resultCode != Activity.RESULT_OK) {
                session.send(AskAnswer.Cancelled)
                return@launch
            }
            val uri = result.data?.data
            if (uri == null) {
                session.send(AskAnswer.Refused(Refusal.Failed))
                return@launch
            }
            readContact(context, session) { readSessionContact(it, uri) }
        }
    } else {
        val intent = Intent(Intent.ACTION_PICK, ContactsContract.CommonDataKinds.Phone.CONTENT_URI)
        session.launch(ActivityResultContracts.StartActivityForResult(), intent) { result ->
            if (result.resultCode != Activity.RESULT_OK) {
                session.send(AskAnswer.Cancelled)
                return@launch
            }
            val uri = result.data?.data
            if (uri == null) {
                session.send(AskAnswer.Refused(Refusal.Failed))
                return@launch
            }
            readContact(context, session) { readOlderContact(context, uri) }
        }
    }
}

private fun readContact(context: Context, session: AskSession, read: (ContentResolver) -> AskContact) {
    AskFiles.offMain({ read(context.contentResolver) }) { outcome ->
        outcome.fold(
            { contact -> session.send(AskAnswer.Contact(contact)) },
            { session.send(AskAnswer.Refused(Refusal.Failed)) },
        )
    }
}

private fun readSessionContact(resolver: ContentResolver, uri: Uri): AskContact {
    val projection = arrayOf(
        ContactsContract.Contacts.LOOKUP_KEY,
        ContactsContract.Contacts.DISPLAY_NAME_PRIMARY,
        ContactsContract.Data.MIMETYPE,
        ContactsContract.Data.DATA1,
    )
    val keys = mutableSetOf<String>()
    var identifier: String? = null
    var name: String? = null
    val phones = linkedSetOf<String>()
    val addresses = linkedSetOf<String>()
    resolver.query(uri, projection, null, null, null)?.use { cursor ->
        val lookup = cursor.getColumnIndexOrThrow(ContactsContract.Contacts.LOOKUP_KEY)
        val display = cursor.getColumnIndexOrThrow(ContactsContract.Contacts.DISPLAY_NAME_PRIMARY)
        val mime = cursor.getColumnIndexOrThrow(ContactsContract.Data.MIMETYPE)
        val data = cursor.getColumnIndexOrThrow(ContactsContract.Data.DATA1)
        while (cursor.moveToNext()) {
            val key = cursor.getString(lookup).orEmpty()
            if (key.isNotBlank()) {
                keys += key
                identifier = key
            }
            val shown = cursor.getString(display)
            if (!shown.isNullOrBlank()) name = shown
            val value = cursor.getString(data)?.trim().orEmpty()
            if (value.isEmpty()) continue
            when (cursor.getString(mime)) {
                ContactsContract.CommonDataKinds.Phone.CONTENT_ITEM_TYPE -> phones += value
                ContactsContract.CommonDataKinds.StructuredPostal.CONTENT_ITEM_TYPE -> addresses += value
            }
        }
    } ?: throw IllegalStateException("the contact picker returned no cursor")
    if (keys.size > 1) throw IllegalStateException("the contact picker returned more than one person")
    val id = identifier?.takeIf { it.isNotBlank() } ?: throw IllegalStateException("the contact has no identifier")
    return AskContact(id, name?.trim()?.takeIf { it.isNotEmpty() } ?: id, phones.toList(), addresses.toList())
}

private fun readOlderContact(context: Context, uri: Uri): AskContact {
    val resolver = context.contentResolver
    var number: String? = null
    var name: String? = null
    var lookupKey: String? = null
    var contactId: String? = null
    val projection = arrayOf(
        ContactsContract.CommonDataKinds.Phone.NUMBER,
        ContactsContract.Contacts.DISPLAY_NAME_PRIMARY,
        ContactsContract.Contacts.LOOKUP_KEY,
        ContactsContract.CommonDataKinds.Phone.CONTACT_ID,
    )
    resolver.query(uri, projection, null, null, null)?.use { cursor ->
        if (!cursor.moveToFirst()) throw IllegalStateException("the contact picker returned nothing")
        number = cursor.getString(cursor.getColumnIndexOrThrow(ContactsContract.CommonDataKinds.Phone.NUMBER))
        name = cursor.getString(cursor.getColumnIndexOrThrow(ContactsContract.Contacts.DISPLAY_NAME_PRIMARY))
        lookupKey = cursor.getString(cursor.getColumnIndexOrThrow(ContactsContract.Contacts.LOOKUP_KEY))
        val idColumn = cursor.getColumnIndex(ContactsContract.CommonDataKinds.Phone.CONTACT_ID)
        if (idColumn >= 0) contactId = cursor.getString(idColumn)
    } ?: throw IllegalStateException("the contact picker returned no cursor")

    val phones = linkedSetOf<String>()
    val addresses = linkedSetOf<String>()
    number?.trim()?.takeIf { it.isNotEmpty() }?.let(phones::add)
    val id = contactId
    if (id != null && context.checkSelfPermission(Manifest.permission.READ_CONTACTS) == PackageManager.PERMISSION_GRANTED) {
        try {
            resolver.query(
                ContactsContract.Data.CONTENT_URI,
                arrayOf(ContactsContract.Data.MIMETYPE, ContactsContract.Data.DATA1),
                "${ContactsContract.Data.CONTACT_ID} = ?",
                arrayOf(id),
                null,
            )?.use { cursor ->
                val mime = cursor.getColumnIndexOrThrow(ContactsContract.Data.MIMETYPE)
                val data = cursor.getColumnIndexOrThrow(ContactsContract.Data.DATA1)
                while (cursor.moveToNext()) {
                    val value = cursor.getString(data)?.trim().orEmpty()
                    if (value.isEmpty()) continue
                    when (cursor.getString(mime)) {
                        ContactsContract.CommonDataKinds.Phone.CONTENT_ITEM_TYPE -> phones += value
                        ContactsContract.CommonDataKinds.StructuredPostal.CONTENT_ITEM_TYPE -> addresses += value
                    }
                }
            }
        } catch (_: Exception) {
            // The picked row is still a valid answer when the wider read is refused.
        }
    }
    val identifier = lookupKey?.takeIf { it.isNotBlank() }
        ?: id?.takeIf { it.isNotBlank() }
        ?: uri.lastPathSegment?.takeIf { it.isNotBlank() }
        ?: throw IllegalStateException("the contact has no identifier")
    return AskContact(identifier, name?.trim()?.takeIf { it.isNotEmpty() } ?: identifier, phones.toList(), addresses.toList())
}

private fun showContact(contact: AskContact, session: AskSession, activity: ComponentActivity) {
    if (contact.identifier.isBlank()) {
        session.send(AskAnswer.Refused(Refusal.Failed))
        return
    }
    val id = contact.identifier.toLongOrNull()
    val uri = if (id != null) {
        android.content.ContentUris.withAppendedId(ContactsContract.Contacts.CONTENT_URI, id)
    } else {
        ContactsContract.Contacts.CONTENT_LOOKUP_URI.buildUpon()
            .appendPath(contact.identifier)
            .build()
    }
    session.present(Intent(Intent.ACTION_VIEW, uri))
}
