// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

package ms.air

import android.app.AlarmManager
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.net.ConnectivityManager
import android.net.Network
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import android.os.SystemClock
import android.provider.Settings
import android.util.Log
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat

private const val TAG = "BackgroundConnection"

/**
 * Settings of the background connection.
 * 
 * It's important that it stays readable without Flutter, so that
 * we can decide whether to start the foreground service in the BOOT_RECEIVER.
 */
object BackgroundConnectionPrefs {
    private const val NAME = "background_connection"
    private const val ENABLED = "enabled"
    private const val HAS_USER = "has_user"
    private const val DOZE_BANNER_DISMISSED = "doze_banner_dismissed"

    private fun prefs(context: Context) =
        context.getSharedPreferences(NAME, Context.MODE_PRIVATE)

    fun enabled(context: Context) = prefs(context).getBoolean(ENABLED, true)
    fun setEnabled(context: Context, value: Boolean) =
        prefs(context).edit().putBoolean(ENABLED, value).apply()

    fun dozeBannerDismissed(context: Context) =
        prefs(context).getBoolean(DOZE_BANNER_DISMISSED, false)

    fun setDozeBannerDismissed(context: Context) =
        prefs(context).edit().putBoolean(DOZE_BANNER_DISMISSED, true).apply()

    fun hasUser(context: Context) = prefs(context).getBoolean(HAS_USER, false)
    fun setHasUser(context: Context, value: Boolean) =
        prefs(context).edit().putBoolean(HAS_USER, value).apply()
}

/**
 * Keeps the app, and with it the queue stream, alive in the background, in
 * place of push notifications.
 *
 * The stream itself is the UI's, see `QueueContext` in applogic, which listens
 * with server keep-alives while in the background. This service keeps the
 * process and the Flutter engine running, see [AirEngine], and tells Dart to
 * check the stream, since timers don't run while the device sleeps.
 */
class BackgroundConnectionService : Service() {
    companion object {
        /** 2.5 keep-alive intervals, see `BACKGROUND_SERVER_KEEP_ALIVE` in applogic */
        private const val CHECK_INTERVAL_MS = 5 * 60 * 1000L * 5 / 2
        private const val CHANNEL_ID = "background_connection"
        // Chat notifications use 0
        private const val NOTIFICATION_ID = 1
        private const val NETWORK_DEBOUNCE_MS = 1_500L
        // Enough for a reconnect and the username fetch. Dart answers before the
        // reconnect is done, so it is not released on the answer.
        private const val WAKE_LOCK_TIMEOUT_MS = 15_000L

        @Volatile
        var running = false
            private set

        private val handler = Handler(Looper.getMainLooper())

        /** Starts the service if enabled and signed in, stops it otherwise. */
        fun update(context: Context) {
            val intent = Intent(context, BackgroundConnectionService::class.java)
            if (BackgroundConnectionPrefs.enabled(context) && BackgroundConnectionPrefs.hasUser(context)) {
                try {
                    ContextCompat.startForegroundService(context, intent)
                } catch (e: Exception) {
                    // Not allowed from the background, retried when the app opens
                    Log.w(TAG, "Failed to start background connection", e)
                }
            } else {
                context.stopService(intent)
            }
        }

        /** Asks Dart to reconnect the stream if it went silent. */
        fun check(context: Context) {
            if (!running) return
            invokeDart(context, "backgroundWake")
            scheduleCheck(context)
        }

        private var wakeLock: PowerManager.WakeLock? = null

        /**
         * Calls `method` in Dart, keeping the device awake meanwhile. The alarm
         * and network callbacks only hold one until they return.
         */
        private fun invokeDart(context: Context, method: String) {
            val lock = wakeLock
                ?: (context.getSystemService(Context.POWER_SERVICE) as PowerManager)
                    .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "air:background-connection")
                    .apply { setReferenceCounted(false) }
                    .also { wakeLock = it }
            lock.acquire(WAKE_LOCK_TIMEOUT_MS)
            handler.post { AirEngine.channel?.invokeMethod(method, null) }
        }

        private fun checkIntent(context: Context) = PendingIntent.getBroadcast(
            context,
            0,
            Intent(context, BackgroundConnectionAlarmReceiver::class.java),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

        /** Inexact, so it costs little in Doze. */
        private fun scheduleCheck(context: Context) {
            val alarmManager = context.getSystemService(Context.ALARM_SERVICE) as AlarmManager
            alarmManager.setAndAllowWhileIdle(
                AlarmManager.ELAPSED_REALTIME_WAKEUP,
                SystemClock.elapsedRealtime() + CHECK_INTERVAL_MS,
                checkIntent(context),
            )
        }

        private fun cancelCheck(context: Context) {
            val alarmManager = context.getSystemService(Context.ALARM_SERVICE) as AlarmManager
            alarmManager.cancel(checkIntent(context))
        }
    }

    private var network: Network? = null
    private val restartOnNetworkChange = Runnable { invokeDart(this, "reconnectQueue") }

    private val networkCallback = object : ConnectivityManager.NetworkCallback() {
        override fun onAvailable(network: Network) {
            val previous = this@BackgroundConnectionService.network
            this@BackgroundConnectionService.network = network
            // The first callback reports the network at registration
            if (previous == null || previous == network) return
            Log.i(TAG, "Network changed, restarting the queue stream")
            handler.removeCallbacks(restartOnNetworkChange)
            handler.postDelayed(restartOnNetworkChange, NETWORK_DEBOUNCE_MS)
        }
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        ServiceCompat.startForeground(
            this,
            NOTIFICATION_ID,
            notification(),
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                ServiceInfo.FOREGROUND_SERVICE_TYPE_REMOTE_MESSAGING
            } else {
                0
            },
        )
        // Without an activity, e.g. after a reboot, Dart starts without UI
        AirEngine.ensure(this, headless = true)
        if (!running) {
            running = true
            val connectivityManager =
                getSystemService(Context.CONNECTIVITY_SERVICE) as ConnectivityManager
            connectivityManager.registerDefaultNetworkCallback(networkCallback)
            scheduleCheck(this)
        }
        return START_STICKY
    }

    override fun onDestroy() {
        running = false
        val connectivityManager =
            getSystemService(Context.CONNECTIVITY_SERVICE) as ConnectivityManager
        connectivityManager.unregisterNetworkCallback(networkCallback)
        handler.removeCallbacks(restartOnNetworkChange)
        cancelCheck(this)
        super.onDestroy()
    }

    private fun notification(): android.app.Notification {
        val builder = NotificationCompat.Builder(this, CHANNEL_ID)
            .setContentText("Receiving messages in the background")
            .setSmallIcon(R.drawable.ic_notification)
            .setPriority(NotificationCompat.PRIORITY_MIN)
            .setOngoing(true)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val notificationManager =
                getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
            notificationManager.createNotificationChannel(
                NotificationChannel(
                    CHANNEL_ID, "Background connection", NotificationManager.IMPORTANCE_MIN
                ).apply { setShowBadge(false) }
            )
            // Tapping opens the channel settings, where the notification can be hidden
            val settings = Intent(Settings.ACTION_CHANNEL_NOTIFICATION_SETTINGS)
                .putExtra(Settings.EXTRA_APP_PACKAGE, packageName)
                .putExtra(Settings.EXTRA_CHANNEL_ID, CHANNEL_ID)
            builder.setContentIntent(
                PendingIntent.getActivity(this, 0, settings, PendingIntent.FLAG_IMMUTABLE)
            )
        }
        return builder.build()
    }
}

/** Restarts the connection after a reboot. */
class BackgroundConnectionBootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action == Intent.ACTION_BOOT_COMPLETED) {
            BackgroundConnectionService.update(context)
        }
    }
}

/** Checks the queue stream, see [BackgroundConnectionService.check]. */
class BackgroundConnectionAlarmReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        BackgroundConnectionService.check(context)
    }
}
