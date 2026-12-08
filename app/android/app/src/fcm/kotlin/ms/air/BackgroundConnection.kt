// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

package ms.air

import android.content.Context
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel

/** No background connection with FCM, push notifications wake the app instead. */
object BackgroundConnection {
    const val SUPPORTED = false

    @Suppress("UNUSED_PARAMETER")
    fun handleMethodCall(context: Context, call: MethodCall, result: MethodChannel.Result): Boolean =
        false
}
