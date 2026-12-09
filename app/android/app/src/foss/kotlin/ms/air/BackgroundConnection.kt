// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

package ms.air

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.PowerManager
import android.provider.Settings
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

            "bgConnSetEnabled" -> {
                BackgroundConnectionPrefs.setEnabled(context, call.argument<Boolean>("enabled") == true)
                BackgroundConnectionService.update(context)
                result.success(null)
            }

            "bgConnShowDozeBanner" -> {
                val powerManager = context.getSystemService(Context.POWER_SERVICE) as PowerManager
                result.success(
                    BackgroundConnectionPrefs.enabled(context) &&
                        !BackgroundConnectionPrefs.dozeBannerDismissed(context) &&
                        !powerManager.isIgnoringBatteryOptimizations(context.packageName)
                )
            }

            "bgConnRequestIgnoreBatteryOptimizations" -> {
                val intent = Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS)
                    .setData(Uri.parse("package:${context.packageName}"))
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                context.startActivity(intent)
                result.success(null)
            }

            "bgConnDismissDozeBanner" -> {
                BackgroundConnectionPrefs.setDozeBannerDismissed(context)
                result.success(null)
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
