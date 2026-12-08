// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

package ms.air

import android.content.Context
import android.os.Handler
import android.os.Looper
import android.util.Base64
import io.flutter.Log
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel

private const val TAG = "AppChannel"

/**
 * Method channel calls that need no activity.
 *
 * Also handled while the engine runs without one, see [AirEngine].
 */
object AppChannel {
    /** Handles `call` if it is one of these. */
    fun handle(context: Context, call: MethodCall, result: MethodChannel.Result): Boolean {
        when (call.method) {
            "getDeviceToken" -> {
                PushToken.fetch { result.success(it) }
            }

            "getPendingAdmissionChallenge" -> {
                result.success(AdmissionChallenges.take())
            }

            "getDatabasesDirectory" -> {
                val databasePath = context.filesDir.absolutePath
                Log.d(TAG, "Application database path: $databasePath")
                result.success(databasePath)
            }

            "sendNotification" -> {
                val identifier: String? = call.argument("identifier")
                val title: String? = call.argument("title")
                val body: String? = call.argument("body")
                val chatId: ChatId? =
                    call.argument<String>("chatId")?.let { ChatId(it) }
                val conversation: ConversationNotification? =
                    decodeConversationArgument(call.argument("conversation"))

                if (identifier != null && title != null && body != null) {
                    val notification =
                        NotificationContent(identifier, title, body, chatId, conversation)
                    // Decodes avatars and pushes the conversation shortcut,
                    // so off the main thread and in order with the other
                    // shortcut operations.
                    backgroundCall(result) { Notifications.showNotification(context, notification) }
                } else {
                    result.error(
                        "DeserializeError",
                        "Failed to decode notification arguments ${call.arguments}",
                        ""
                    )
                }
            }

            "getActiveNotifications" -> {
                val notifications = Notifications.getActiveNotifications(context)
                val res: ArrayList<Map<String, Any?>> = ArrayList(notifications.map { handle ->
                    mapOf<String, Any?>(
                        "identifier" to handle.notificationId,
                        "chatId" to handle.chatId
                    )
                })
                result.success(res)
            }

            "cancelNotifications" -> {
                val identifiers: ArrayList<String>? = call.argument("identifiers")
                if (identifiers != null) {
                    Notifications.cancelNotifications(context, identifiers)
                    result.success(null)
                } else {
                    result.error(
                        "DeserializeError", "Failed to decode 'identifiers' arguments", ""
                    )
                }
            }

            "publishShareShortcut" -> {
                val target = decodeShareTargetArgument(call.arguments)
                if (target == null) {
                    result.error(
                        "DeserializeError",
                        "Failed to decode share target ${call.arguments}",
                        ""
                    )
                    return true
                }
                backgroundCall(result) { Notifications.publishShareShortcut(context, target) }
            }

            "reportShareShortcutUsed" -> {
                val chatId = call.argument<String>("chatId")
                if (chatId == null) {
                    result.error("DeserializeError", "Missing 'chatId' argument", "")
                    return true
                }
                backgroundCall(result) { Notifications.reportShareShortcutUsed(context, chatId) }
            }

            "clearShareTargets" -> {
                backgroundCall(result) { Notifications.clearShareShortcuts(context) }
            }

            "getShareShortcutIds" -> {
                backgroundCall(result) { Notifications.shareShortcutIds(context) }
            }

            "removeShareShortcuts" -> {
                val ids = call.argument<List<String>>("ids").orEmpty()
                backgroundCall(result) { Notifications.removeShareShortcuts(context, ids) }
            }

            else -> return false
        }
        return true
    }

    // Decodes the optional `conversation` argument of the `sendNotification`
    // method channel call.
    //
    // Decoding is defensive: any missing or wrongly-typed field falls back to
    // no conversation (plain notification) rather then falling the whole call.
    private fun decodeConversationArgument(raw: Any?): ConversationNotification? {
        val map = raw as? Map<*, *> ?: return null
        return try {
            val chatTitle = map["chatTitle"] as? String ?: return null
            val isGroup = map["isGroup"] as? Boolean ?: return null
            val ownDisplayName = map["ownDisplayName"] as? String ?: return null
            val alert = map["alert"] as? Boolean ?: return null
            val newestTimestamp = map["newestTimestamp"] as? String ?: return null
            val participants = (map["participants"] as? List<*>)
                ?.mapNotNull { decodeParticipantsArgument(it) } ?: return null
            val messages = (map["messages"] as? List<*>)
                ?.mapNotNull { decodeMessageArgument(it) } ?: return null
            val chatAvatar =
                (map["chatAvatar"] as? ByteArray)?.let { Base64.encodeToString(it, Base64.NO_WRAP) }

            ConversationNotification(
                chatTitle = chatTitle,
                isGroup = isGroup,
                ownDisplayName = ownDisplayName,
                participants = participants,
                messages = messages,
                alert = alert,
                newestTimestamp = newestTimestamp,
                chatAvatar = chatAvatar
            )
        } catch (e: Exception) {
            Log.w(TAG, "Failed to decode conversation notification argument", e)
            null
        }
    }

    private fun decodeParticipantsArgument(raw: Any?): ConversationParticipant? {
        val map = raw as? Map<*, *> ?: return null
        val uuid = map["uuid"] as? String ?: return null
        val displayName = map["displayName"] as? String ?: return null
        val avatar =
            (map["avatar"] as? ByteArray)?.let { Base64.encodeToString(it, Base64.NO_WRAP) }
        return ConversationParticipant(uuid = uuid, displayName = displayName, avatar = avatar)
    }

    private fun decodeMessageArgument(raw: Any?): ConversationMessage? {
        val map = raw as? Map<*, *> ?: return null
        // Absent for system messages
        val senderUuid = map["senderUuid"] as? String
        val text = map["text"] as? String ?: return null
        val isReaction = map["isReaction"] as? Boolean ?: return null
        val timestamp = (map["timestamp"] as? Number)?.toLong() ?: return null
        return ConversationMessage(
            senderUuid = senderUuid,
            text = text,
            isReaction = isReaction,
            timestamp = timestamp
        )
    }

    private fun decodeShareTargetArgument(raw: Any?): ShareTarget? {
        val map = raw as? Map<*, *> ?: return null
        val chatId = map["chatId"] as? String ?: return null
        val title = map["title"] as? String ?: return null
        val avatar = map["picture"] as? ByteArray
        return ShareTarget(chatId = chatId, title = title, avatar = avatar)
    }

    private val mainHandler = Handler(Looper.getMainLooper())

    // Runs a shortcut or notification operation in the background and
    // answers Dart once it is done. Always answers, so the Dart update chain
    // never stalls.
    private fun <T> backgroundCall(result: MethodChannel.Result, op: () -> T) {
        Notifications.runInBackground {
            val outcome = runCatching(op)
            mainHandler.post {
                outcome.fold(
                    onSuccess = { result.success(if (it is Unit) null else it) },
                    onFailure = { result.error("BackgroundOpError", it.message, null) },
                )
            }
        }
    }
}
