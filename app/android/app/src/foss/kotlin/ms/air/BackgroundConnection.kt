// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

package ms.air

import android.content.Context
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel

/** Method channel calls for the background connection. */
object BackgroundConnection {
    const val SUPPORTED = true

    /** Handles `call` if it belongs to the background connection. */
    fun handleMethodCall(context: Context, call: MethodCall, result: MethodChannel.Result): Boolean {
        when (call.method) {
            "bgConnIsEnabled" -> {
                result.success(BackgroundConnectionPrefs.enabled(context))
            }

            "bgConnUserChanged" -> {
                BackgroundConnectionPrefs.setHasUser(context, call.argument<Boolean>("hasUser") == true)
                BackgroundConnectionService.update(context)
                result.success(null)
            }

            else -> return false
        }
        return true
    }
}
