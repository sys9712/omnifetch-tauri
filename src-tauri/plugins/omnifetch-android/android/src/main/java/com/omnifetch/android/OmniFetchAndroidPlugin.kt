package com.omnifetch.android

import android.app.Activity
import android.app.DownloadManager
import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context
import android.content.Intent
import android.media.MediaScannerConnection
import android.os.Build
import android.util.Log
import android.webkit.MimeTypeMap
import androidx.core.app.NotificationCompat
import java.io.File
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import com.yausername.ffmpeg.FFmpeg
import com.yausername.youtubedl_android.YoutubeDL
import com.yausername.youtubedl_android.YoutubeDLRequest
import kotlinx.coroutines.CoroutineExceptionHandler
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch

@InvokeArg
class FetchMetadataArgs {
    var url: String = ""
    var cookiesFile: String? = null
    var proxyUrl: String? = null
}

@InvokeArg
class StartDownloadArgs {
    var taskId: String = ""
    var title: String = "OmniFetch"
    var url: String = ""
    var args: List<String> = emptyList()
}

@InvokeArg
class CancelDownloadArgs {
    var taskId: String = ""
}

@InvokeArg
class ShowNotificationArgs {
    var title: String = "萬象流影"
    var body: String = ""
}

@InvokeArg
class OpenLocalPathArgs {
    var path: String = ""
}

@TauriPlugin
class OmniFetchAndroidPlugin(private val activity: Activity) : Plugin(activity) {

    companion object {
        @Volatile
        private var activeInstance: OmniFetchAndroidPlugin? = null

        @Volatile
        private var pendingSharedUrl: String? = null

        fun emitProgress(payload: JSObject) {
            activeInstance?.trigger("downloadProgress", payload)
            activeInstance?.dispatchToWebView("omnifetch-download-progress", payload)
        }

        fun setPendingSharedUrl(url: String?) {
            val clean = url?.trim()
            if (clean.isNullOrEmpty()) return
            pendingSharedUrl = clean
            val payload = JSObject().apply { put("url", clean) }
            activeInstance?.trigger("sharedUrl", payload)
            activeInstance?.dispatchToWebView("omnifetch-shared-url", payload)
        }
    }

    private val exceptionHandler = CoroutineExceptionHandler { _, throwable ->
        Log.e("OmniFetchPlugin", "Uncaught coroutine error", throwable)
    }
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO + exceptionHandler)

    @Volatile
    private var initialized = false

    @Volatile
    private var webViewRef: android.webkit.WebView? = null

    override fun load(webView: android.webkit.WebView) {
        super.load(webView)
        webViewRef = webView
        activeInstance = this
    }

    /**
     * 直接透過 WebView 的 `evaluateJavascript` 派發 `CustomEvent` 至前端。
     * 設計思路：Tauri v2 外掛的 `addPluginListener` 依賴 `register_listener` ACL 權限，
     * 在純行動端外掛上容易被靜默阻擋導致進度與完成事件完全遺失（佇列卡在 0%）。
     */
    private fun dispatchToWebView(eventName: String, payload: JSObject) {
        val targetWebView = webViewRef ?: return
        val safeJson = payload.toString()
            .replace("\u2028", "\\u2028")
            .replace("\u2029", "\\u2029")
        activity.runOnUiThread {
            try {
                targetWebView.evaluateJavascript(
                    "window.dispatchEvent(new CustomEvent('$eventName', { detail: $safeJson }));",
                    null
                )
            } catch (e: Throwable) {
                Log.w("OmniFetchPlugin", "dispatchToWebView failed for $eventName", e)
            }
        }
    }

    @Command
    fun consumeSharedUrl(invoke: Invoke) {
        val url = pendingSharedUrl
        pendingSharedUrl = null
        invoke.resolve(JSObject().apply { put("url", url) })
    }

    @Command
    fun initialize(invoke: Invoke) {
        scope.launch {
            try {
                ensureInitialized()
                invoke.resolve(JSObject().apply { put("ok", true) })
            } catch (e: Throwable) {
                Log.e("OmniFetchPlugin", "initialize failed", e)
                val detail = "${e::class.java.simpleName}: ${e.message ?: e.cause?.message ?: e.toString()}"
                invoke.reject(detail)
            }
        }
    }

    @Command
    fun fetchMetadata(invoke: Invoke) {
        val args = invoke.parseArgs(FetchMetadataArgs::class.java)
        if (args.url.isBlank()) {
            invoke.reject("URL is empty")
            return
        }
        scope.launch {
            try {
                ensureInitialized()
                val req = YoutubeDLRequest(args.url).apply {
                    addOption("--dump-single-json")
                    addOption("--flat-playlist")
                    addOption("--no-warnings")
                    addOption("--no-check-certificates")
                    if (!args.cookiesFile.isNullOrBlank()) {
                        addOption("--cookies", args.cookiesFile!!)
                    }
                    if (!args.proxyUrl.isNullOrBlank()) {
                        addOption("--proxy", args.proxyUrl!!)
                    }
                }
                val response = YoutubeDL.getInstance().execute(req)
                invoke.resolve(JSObject().apply { put("json", response.out) })
            } catch (e: Throwable) {
                Log.e("OmniFetchPlugin", "fetchMetadata failed", e)
                invoke.reject(e.message ?: e.toString())
            }
        }
    }

    @Command
    fun startDownload(invoke: Invoke) {
        val args = invoke.parseArgs(StartDownloadArgs::class.java)
        scope.launch {
            try {
                ensureInitialized()
                DownloadForegroundService.startDownload(
                    activity.applicationContext,
                    args.taskId,
                    args.title,
                    args.url,
                    ArrayList(args.args)
                )
                invoke.resolve(JSObject().apply { put("ok", true) })
            } catch (e: Throwable) {
                Log.e("OmniFetchPlugin", "startDownload failed", e)
                invoke.reject(e.message ?: e.toString())
            }
        }
    }

    @Command
    fun cancelDownload(invoke: Invoke) {
        val args = invoke.parseArgs(CancelDownloadArgs::class.java)
        try {
            DownloadForegroundService.cancelDownload(activity.applicationContext, args.taskId)
        } catch (e: Throwable) {
            Log.e("OmniFetchPlugin", "cancelDownload failed", e)
        }
        invoke.resolve(JSObject().apply { put("ok", true) })
    }

    @Command
    fun getVersion(invoke: Invoke) {
        scope.launch {
            try {
                ensureInitialized()
                val ver = YoutubeDL.getInstance().version(activity.applicationContext) ?: "Unknown"
                invoke.resolve(JSObject().apply { put("version", ver) })
            } catch (e: Throwable) {
                Log.e("OmniFetchPlugin", "getVersion failed", e)
                invoke.resolve(JSObject().apply { put("version", "Unknown") })
            }
        }
    }

    @Command
    fun updateEngine(invoke: Invoke) {
        scope.launch {
            try {
                ensureInitialized()
                val status = YoutubeDL.getInstance().updateYoutubeDL(
                    activity.applicationContext,
                    YoutubeDL.UpdateChannel.STABLE
                )
                val ver = YoutubeDL.getInstance().version(activity.applicationContext) ?: "Unknown"
                val updated = status == YoutubeDL.UpdateStatus.DONE
                invoke.resolve(JSObject().apply {
                    put("updated", updated)
                    put("version", ver)
                    put("message", status?.name ?: "DONE")
                })
            } catch (e: Throwable) {
                Log.e("OmniFetchPlugin", "updateEngine failed", e)
                invoke.reject(e.message ?: e.toString())
            }
        }
    }

    @Command
    fun showStatusNotification(invoke: Invoke) {
        val args = invoke.parseArgs(ShowNotificationArgs::class.java)
        try {
            val channelId = "omnifetch_alerts"
            val manager = activity.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                val channel = NotificationChannel(
                    channelId,
                    "萬象流影 通知",
                    NotificationManager.IMPORTANCE_DEFAULT
                )
                manager.createNotificationChannel(channel)
            }
            val notification = NotificationCompat.Builder(activity, channelId)
                .setContentTitle(args.title)
                .setContentText(args.body)
                .setSmallIcon(android.R.drawable.stat_sys_download_done)
                .setAutoCancel(true)
                .build()
            manager.notify((System.currentTimeMillis() % 100000).toInt(), notification)
        } catch (e: Throwable) {
            Log.w("OmniFetchPlugin", "showStatusNotification failed", e)
        }
        invoke.resolve(JSObject().apply { put("ok", true) })
    }

    @Command
    fun openLocalPath(invoke: Invoke) {
        val args = invoke.parseArgs(OpenLocalPathArgs::class.java)
        val rawPath = args.path.trim()
        if (rawPath.isEmpty()) {
            invoke.reject("路徑為空")
            return
        }
        val target = File(rawPath)
        try {
            if (target.isDirectory) {
                val dlIntent = Intent(DownloadManager.ACTION_VIEW_DOWNLOADS).apply {
                    addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                }
                activity.startActivity(dlIntent)
                invoke.resolve(JSObject().apply { put("ok", true) })
                return
            }

            if (!target.exists()) {
                invoke.reject("找不到檔案：$rawPath")
                return
            }

            val ext = target.extension.lowercase()
            val guessedMime = MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext)
                ?: when (ext) {
                    "mp4", "mkv", "webm", "mov" -> "video/*"
                    "mp3", "m4a", "flac", "opus", "wav" -> "audio/*"
                    else -> "*/*"
                }

            MediaScannerConnection.scanFile(
                activity.applicationContext,
                arrayOf(target.absolutePath),
                arrayOf(guessedMime)
            ) { _, uri ->
                if (uri == null) {
                    invoke.reject("無法建立媒體開啟連結（$rawPath）")
                    return@scanFile
                }
                activity.runOnUiThread {
                    try {
                        val viewIntent = Intent(Intent.ACTION_VIEW).apply {
                            setDataAndType(uri, guessedMime)
                            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
                        }
                        activity.startActivity(viewIntent)
                        invoke.resolve(JSObject().apply { put("ok", true) })
                    } catch (e: Throwable) {
                        Log.e("OmniFetchPlugin", "openLocalPath launch failed", e)
                        invoke.reject("無法開啟檔案：${e.message ?: e.toString()}")
                    }
                }
            }
        } catch (e: Throwable) {
            Log.e("OmniFetchPlugin", "openLocalPath failed", e)
            invoke.reject("無法開啟：${e.message ?: e.toString()}")
        }
    }

    private fun ensureInitialized() {
        if (initialized) return
        synchronized(this) {
            if (initialized) return
            YoutubeDL.getInstance().init(activity.applicationContext)
            try {
                FFmpeg.getInstance().init(activity.applicationContext)
            } catch (e: Throwable) {
                Log.w("OmniFetchPlugin", "FFmpeg init warning", e)
            }
            initialized = true
        }
    }
}
