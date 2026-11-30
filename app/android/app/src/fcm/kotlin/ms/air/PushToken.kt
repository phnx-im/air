// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

package ms.air

import android.content.Context
import android.util.Log
import com.google.firebase.messaging.FirebaseMessaging

private const val TAG = "PushToken"

/** Device token of the platform push service, here FCM. */
object PushToken {
    /** Calls [onResult] with the FCM registration token, or null on failure. */
    fun fetch(context: Context, onResult: (String?) -> Unit) {
        FirebaseMessaging.getInstance().token.addOnCompleteListener { task ->
            if (task.isSuccessful) {
                onResult(task.result)
            } else {
                Log.w(TAG, "Fetching FCM registration token failed", task.exception)
                onResult(null)
            }
        }
    }
}
