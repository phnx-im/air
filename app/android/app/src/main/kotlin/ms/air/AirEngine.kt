// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

package ms.air

import android.content.Context
import androidx.annotation.MainThread
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.embedding.engine.FlutterEngineCache
import io.flutter.embedding.engine.dart.DartExecutor
import io.flutter.plugin.common.MethodChannel

/**
 * A Flutter engine that outlives the activity, so the app keeps running in
 * the background.
 *
 * Only used where [BackgroundConnection.SUPPORTED]. Dart runs `main` once
 * per engine, so what it asks for once at startup is kept here, not in the
 * activity.
 */
object AirEngine {
    const val ID = "air"

    /** Dart entrypoint argument when started without UI, see `main.dart` */
    const val HEADLESS_ARG = "--headless"

    @Volatile
    var channel: MethodChannel? = null
        private set

    /** Whether Dart listens for notification taps */
    @Volatile
    var dartListeningForNotifications = false

    /** Whether Dart listens for opened links */
    @Volatile
    var dartListeningForLinks = false

    /** Whether Dart asked for a share at startup */
    @Volatile
    var dartAskedForShare = false

    @Volatile
    var splashScreenDismissed = false

    /** Starts the engine unless it runs. */
    @MainThread
    fun ensure(context: Context, headless: Boolean): FlutterEngine {
        FlutterEngineCache.getInstance().get(ID)?.let { return it }
        val app = context.applicationContext
        val engine = FlutterEngine(app)
        channel = MethodChannel(engine.dartExecutor.binaryMessenger, MainActivity.CHANNEL_NAME)
        useHeadlessHandler(app)
        engine.dartExecutor.executeDartEntrypoint(
            DartExecutor.DartEntrypoint.createDefault(),
            if (headless) listOf(HEADLESS_ARG) else emptyList(),
        )
        FlutterEngineCache.getInstance().put(ID, engine)
        return engine
    }

    /** Answers the calls from Dart while no activity is attached. */
    fun useHeadlessHandler(context: Context) {
        channel?.setMethodCallHandler { call, result ->
            when (call.method) {
                "getInitialNotification" -> {
                    dartListeningForNotifications = true
                    result.success(null)
                }

                "getInitialLink" -> {
                    dartListeningForLinks = true
                    result.success(null)
                }

                "getInitialShare" -> {
                    dartAskedForShare = true
                    result.success(null)
                }

                "dismissSplashScreen" -> {
                    splashScreenDismissed = true
                    result.success(null)
                }

                else -> if (
                    !AppChannel.handle(context, call, result) &&
                    !BackgroundConnection.handleMethodCall(context, call, result)
                ) {
                    result.notImplemented()
                }
            }
        }
    }
}
