// SPDX-FileCopyrightText: 2024 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

package ms.air

import android.Manifest
import android.content.ActivityNotFoundException
import android.content.ClipboardManager
import android.content.ContentValues
import android.content.ContentValues.TAG
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.content.pm.PackageManager
import android.media.MediaScannerConnection
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.content.ContextCompat
import androidx.core.content.FileProvider
import androidx.core.splashscreen.SplashScreen.Companion.installSplashScreen
import android.util.Base64
import io.flutter.Log
import io.flutter.embedding.android.FlutterFragmentActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodChannel
import android.os.Environment
import android.provider.MediaStore
import android.provider.Settings
import android.webkit.MimeTypeMap
import androidx.core.net.toUri
import java.io.File
import java.io.IOException
import java.lang.ref.WeakReference

class MainActivity : FlutterFragmentActivity() {
    companion object {
        const val CHANNEL_NAME: String = "ms.air/channel"
        private const val APP_DIR_NAME: String = "Air"

        const val SHARE_INTO_CHAT: String = "SHARE_INTO_CHAT"
        const val OPEN_LINK: String = "OPEN_LINK"
        const val EXTRA_LINK: String = "link"

        @Volatile
        private var activeChannelRef: WeakReference<MethodChannel>? = null

        fun activeChannel(): MethodChannel? = activeChannelRef?.get() ?: AirEngine.channel

        /** Whether the engine outlives this activity, see [AirEngine] */
        private val cachedEngine: Boolean
            get() = BackgroundConnection.SUPPORTED
    }

    private var channel: MethodChannel? = null

    private var pendingNotificationPermissionResult: MethodChannel.Result? = null

    private val notificationPermissionLauncher =
        registerForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
            pendingNotificationPermissionResult?.success(granted)
            pendingNotificationPermissionResult = null
        }

    private var pendingInitialNotification: Map<String, String?>? = null

    // Whether Dart listens for notification taps
    private var dartListening = false
        get() = if (cachedEngine) AirEngine.dartListeningForNotifications else field
        set(value) {
            if (cachedEngine) AirEngine.dartListeningForNotifications = value else field = value
        }

    private var pendingInitialShare: Map<String, Any?>? = null

    private var pendingInitialLink: String? = null

    // Whether Dart listens for opened links
    private var dartListeningForLinks = false
        get() = if (cachedEngine) AirEngine.dartListeningForLinks else field
        set(value) {
            if (cachedEngine) AirEngine.dartListeningForLinks = value else field = value
        }

    // Dart dismisses it once per engine
    @Volatile
    private var keepSplashScreenOn = !(cachedEngine && AirEngine.splashScreenDismissed)

    override fun onCreate(savedInstanceState: Bundle?) {
        val splashScreen = installSplashScreen()
        super.onCreate(savedInstanceState)
        splashScreen.setKeepOnScreenCondition { keepSplashScreenOn }

        // We store a potential notification tap or share handoff event, so it
        // can be delivered once the Flutter engine is ready.
        readNotificationPayload(intent)?.let { pendingInitialNotification = it }
        readSharePayload(intent)?.let { pendingInitialShare = it }
        // A recreated activity and one reopened from the recents screen get
        // the intent that first started it, whose link was already opened.
        val replayed = savedInstanceState != null ||
            (intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) != 0
        if (!replayed) {
            readLink(intent)?.let { pendingInitialLink = it }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)

        // Send the notification tap to Dart, or keep it until Dart is ready
        readNotificationPayload(intent)?.let {
            val channel = channel
            if (channel != null && dartListening) {
                channel.invokeMethod("openedNotification", it)
            } else {
                pendingInitialNotification = it
            }
            return
        }
        // Send the link to Dart, or keep it until Dart is ready
        readLink(intent)?.let {
            val channel = channel
            if (channel != null && dartListeningForLinks) {
                channel.invokeMethod("openedLink", it)
            } else {
                pendingInitialLink = it
            }
            return
        }
        // Send the share handoff to Dart directly
        readSharePayload(intent)?.let {
            val channel = channel
            if (channel != null) {
                channel.invokeMethod("sharedIntoChat", it)
            } else {
                pendingInitialShare = it
            }
        }
    }

    private fun readNotificationPayload(intent: Intent): Map<String, String?>? {
        // We only care about intents that represent notification taps
        if (intent.action != Notifications.SELECT_NOTIFICATION) return null
        val notificationId =
            intent.extras?.getString(Notifications.EXTRAS_NOTIFICATION_ID_KEY) ?: return null
        val chatId = intent.extras?.getString(Notifications.EXTRAS_CHAT_ID_KEY)
        return mapOf("identifier" to notificationId, "chatId" to chatId)
    }

    private fun readSharePayload(intent: Intent): Map<String, Any?>? {
        if (intent.action != SHARE_INTO_CHAT) return null
        return PendingShare.take()
    }

    // Links arrive through LinkActivity.
    private fun readLink(intent: Intent): String? {
        if (intent.action != OPEN_LINK) return null
        return intent.getStringExtra(EXTRA_LINK)
    }


    override fun getCachedEngineId(): String? {
        if (!cachedEngine) return super.getCachedEngineId()
        AirEngine.ensure(this, headless = false)
        return AirEngine.ID
    }

    override fun cleanUpFlutterEngine(flutterEngine: FlutterEngine) {
        super.cleanUpFlutterEngine(flutterEngine)

        if (cachedEngine) {
            // Dart keeps running without this activity
            channel = null
            activeChannelRef = null
            AirEngine.useHeadlessHandler(applicationContext)
            return
        }
        channel?.setMethodCallHandler(null)
        channel = null
        activeChannelRef = null
        dartListening = false
        dartListeningForLinks = false
    }

    // Configures the Method Channel to communicate with Flutter
    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)

        channel = AirEngine.channel.takeIf { cachedEngine }
            ?: MethodChannel(flutterEngine.dartExecutor.binaryMessenger, CHANNEL_NAME)
        activeChannelRef = WeakReference(channel)
        channel?.setMethodCallHandler { call, result ->
            when (call.method) {
                "getInitialNotification" -> {
                    dartListening = true
                    val payload = pendingInitialNotification
                    pendingInitialNotification = null
                    result.success(payload)
                }

                "getInitialShare" -> {
                    AirEngine.dartAskedForShare = true
                    val payload = pendingInitialShare
                    pendingInitialShare = null
                    result.success(payload)
                }

                "getInitialLink" -> {
                    dartListeningForLinks = true
                    val link = pendingInitialLink
                    pendingInitialLink = null
                    result.success(link)
                }

                "saveFile" -> {
                    val fileName = call.argument<String>("fileName")
                    val mimeType = call.argument<String>("mimeType")
                    val path = call.argument<String>("path")

                    if (fileName != null && mimeType != null && path != null) {
                        saveFile(fileName, mimeType, File(path), result)
                    } else {
                        result.error(
                            "INVALID_ARGUMENTS",
                            "File name, MIME type, or path not provided",
                            null
                        )
                    }
                }

                "openFile" -> {
                    val path = call.argument<String>("path")
                    val mimeType = call.argument<String>("mimeType")
                    if (path != null) {
                        result.success(openFile(File(path), mimeType))
                    } else {
                        result.error("INVALID_ARGUMENTS", "Path not provided", null)
                    }
                }

                "requestNotificationPermission" -> {
                    handleNotificationPermissionRequest(result)
                }

                "openNotificationSettings" -> {
                    openNotificationSettings()
                    result.success(null)
                }

                "openAppSettings" -> {
                    openAppSettings()
                    result.success(null)
                }

                "dismissSplashScreen" -> {
                    AirEngine.splashScreenDismissed = true
                    keepSplashScreenOn = false
                    result.success(null)
                }

                "getClipboardImage" -> {
                    val clipboard = getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                    val clip = clipboard.primaryClip
                    val item = if (clip != null && clip.itemCount > 0) clip.getItemAt(0) else null
                    val uri = item?.uri
                    val mimeType = uri?.let { contentResolver.getType(it) }

                    // Animated formats and formats image-rs supports are passed to Rust
                    // directly.
                    val preferred = setOf("image/gif", "image/webp", "image/png", "image/jpeg")

                    if (uri != null && mimeType != null && mimeType in preferred) {
                        try {
                            contentResolver.openInputStream(uri)?.use { stream ->
                                val bytes = stream.readBytes()
                                result.success(mapOf("bytes" to bytes, "mimeType" to mimeType))
                                return@setMethodCallHandler
                            }
                        } catch (e: Exception) {
                            Log.e(TAG, "Failed to read clipboard image bytes", e)
                        }
                    }

                    // Fallback for HEIC and other formats the Rust image crate
                    // can't decode.
                    if (uri != null && mimeType != null && mimeType.startsWith("image/")) {
                        try {
                            contentResolver.openInputStream(uri)?.use { stream ->
                                val bitmap = BitmapFactory.decodeStream(stream)
                                if (bitmap != null) {
                                    val outputStream = java.io.ByteArrayOutputStream()
                                    bitmap.compress(Bitmap.CompressFormat.PNG, 100, outputStream)
                                    bitmap.recycle()
                                    result.success(
                                        mapOf(
                                            "bytes" to outputStream.toByteArray(),
                                            "mimeType" to "image/png",
                                        )
                                    )
                                    return@setMethodCallHandler
                                }
                            }
                        } catch (e: Exception) {
                            Log.e(TAG, "Failed to read clipboard image", e)
                        }
                    }
                    result.success(null)
                }

                else -> {
                    if (
                        !AppChannel.handle(applicationContext, call, result) &&
                        !BackgroundConnection.handleMethodCall(applicationContext, call, result)
                    ) {
                        result.notImplemented()
                    }
                }
            }
        }
        if (cachedEngine) deliverToRunningDart()
    }

    // Dart asks for these once per engine, so an engine it already runs on
    // gets them directly.
    private fun deliverToRunningDart() {
        val channel = channel ?: return
        if (dartListening) {
            pendingInitialNotification?.let { channel.invokeMethod("openedNotification", it) }
            pendingInitialNotification = null
        }
        if (dartListeningForLinks) {
            pendingInitialLink?.let { channel.invokeMethod("openedLink", it) }
            pendingInitialLink = null
        }
        if (AirEngine.dartAskedForShare) {
            pendingInitialShare?.let { channel.invokeMethod("sharedIntoChat", it) }
            pendingInitialShare = null
        }
    }

    private fun openNotificationSettings() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) {
            openAppSettings()
            return
        }
        startActivity(
            Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                .putExtra(Settings.EXTRA_APP_PACKAGE, packageName)
        )
    }

    private fun openAppSettings() {
        startActivity(
            Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS)
                .setData(Uri.fromParts("package", packageName, null))
        )
    }

    private fun handleNotificationPermissionRequest(result: MethodChannel.Result) {
        // Pre-Android 13 grants the permission at install time.
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) {
            result.success(true)
            return
        }

        val hasPermission = ContextCompat.checkSelfPermission(
            this,
            Manifest.permission.POST_NOTIFICATIONS
        ) == PackageManager.PERMISSION_GRANTED

        if (hasPermission) {
            result.success(true)
            return
        }

        if (pendingNotificationPermissionResult != null) {
            result.error(
                "ALREADY_PENDING",
                "A notification permission request is already in flight",
                null
            )
            return
        }

        pendingNotificationPermissionResult = result
        notificationPermissionLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
    }

    /** Opens [file] in its default app. False if no app can open it. */
    private fun openFile(file: File, mimeType: String?): Boolean {
        val uri = FileProvider.getUriForFile(this, "$packageName.attachments", file)
        // Senders often label files generically, the extension says more.
        val type = mimeType?.takeUnless { it.isBlank() || it == "application/octet-stream" }
            ?: MimeTypeMap.getSingleton().getMimeTypeFromExtension(file.extension.lowercase())
            ?: mimeType
        val intent = Intent(Intent.ACTION_VIEW)
            .setDataAndType(uri, type)
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        return try {
            startActivity(intent)
            true
        } catch (e: ActivityNotFoundException) {
            Log.w(TAG, "No app opens $type")
            false
        }
    }

    private fun saveFile(
        fileName: String,
        mimeType: String,
        source: File,
        result: MethodChannel.Result
    ) {
        var finalUri: Uri? = null
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                val collectionUri = when {
                    mimeType.startsWith("image/") -> MediaStore.Images.Media.getContentUri(
                        MediaStore.VOLUME_EXTERNAL_PRIMARY
                    )

                    mimeType.startsWith("video/") -> MediaStore.Video.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
                    mimeType.startsWith("audio/") -> MediaStore.Audio.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
                    else -> MediaStore.Downloads.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
                }

                val contentValues = ContentValues().apply {
                    put(MediaStore.MediaColumns.DISPLAY_NAME, fileName)
                    put(MediaStore.MediaColumns.MIME_TYPE, mimeType)
                    val relativePath = when {
                        mimeType.startsWith("image/") -> Environment.DIRECTORY_PICTURES
                        mimeType.startsWith("video/") -> Environment.DIRECTORY_MOVIES
                        mimeType.startsWith("audio/") -> Environment.DIRECTORY_MUSIC
                        else -> Environment.DIRECTORY_DOWNLOADS
                    }
                    put(MediaStore.MediaColumns.RELATIVE_PATH, relativePath + "/" + APP_DIR_NAME)
                    put(MediaStore.MediaColumns.IS_PENDING, 1)
                }

                val resolver = contentResolver
                val uri = resolver.insert(collectionUri, contentValues)
                    ?: throw IOException("Failed to create new MediaStore record.")

                finalUri = uri

                // Write the data
                resolver.openOutputStream(uri).use { outputStream ->
                    outputStream ?: throw IOException("Failed to get output stream.")
                    source.inputStream().use { it.copyTo(outputStream) }
                }

                // Finalize the file
                contentValues.clear()
                contentValues.put(MediaStore.MediaColumns.IS_PENDING, 0)
                resolver.update(uri, contentValues, null, null)

                Log.d(TAG, "Successfully saved file to content:// URI: $uri")
                result.success(null)
            } else {
                val directoryType = when {
                    mimeType.startsWith("image/") -> Environment.DIRECTORY_PICTURES
                    mimeType.startsWith("video/") -> Environment.DIRECTORY_MOVIES
                    mimeType.startsWith("audio/") -> Environment.DIRECTORY_MUSIC
                    else -> Environment.DIRECTORY_DOWNLOADS
                }

                @Suppress("DEPRECATION")
                val directory = Environment.getExternalStoragePublicDirectory(directoryType)
                val appDirectory = File(directory, APP_DIR_NAME)
                if (!appDirectory.exists() && !appDirectory.mkdirs()) {
                    throw IOException("Failed to create directory")
                }

                val file = File(appDirectory, File(fileName).name)
                finalUri = Uri.fromFile(file)

                // Write the data
                source.copyTo(file, overwrite = true)

                // Finalize (scan the file)
                MediaScannerConnection.scanFile(
                    this,
                    arrayOf(file.absolutePath),
                    arrayOf(mimeType),
                    null
                )

                Log.d(TAG, "Successfully saved file to file:// URI: $finalUri")
                result.success(null)
            }
        } catch (e: Exception) {
            Log.e(TAG, "Error saving file", e)
            // If we're on modern Android and an error occurred after creating the URI, delete the orphan entry
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q && finalUri != null) {
                contentResolver.delete(finalUri, null, null)
            }
            result.error("SAVE_ERROR", "Failed to save file: ${e.message}", null)
        }
    }
}
