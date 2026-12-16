package com.omnifetch.android

import android.app.Activity
import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context
import android.content.Intent
import android.os.Build
import android.util.Log
import android.webkit.CookieManager
import androidx.activity.result.ActivityResult
import androidx.core.app.NotificationCompat
import app.tauri.annotation.ActivityCallback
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
import java.io.File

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
class OpenLoginWebViewArgs {
    var url: String = "https://www.threads.com/login"
    var domains: List<String> = emptyList()
}

@InvokeArg
class ShowNotificationArgs {
    var title: String = "萬象流影"
    var body: String = ""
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
        }

        fun setPendingSharedUrl(url: String?) {
            val clean = url?.trim()
            if (clean.isNullOrEmpty()) return
            pendingSharedUrl = clean
            activeInstance?.trigger("sharedUrl", JSObject().apply { put("url", clean) })
        }
    }

    private val exceptionHandler = CoroutineExceptionHandler { _, throwable ->
        Log.e("OmniFetchPlugin", "Uncaught coroutine error", throwable)
    }
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO + exceptionHandler)

    @Volatile
    private var initialized = false

    override fun load(webView: android.webkit.WebView) {
        super.load(webView)
        activeInstance = this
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
                invoke.reject(e.message ?: e.toString())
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
    fun openLoginWebView(invoke: Invoke) {
        val args = invoke.parseArgs(OpenLoginWebViewArgs::class.java)
        val intent = Intent(activity, LoginWebViewActivity::class.java).apply {
            putExtra(LoginWebViewActivity.EXTRA_URL, args.url)
            putStringArrayListExtra(
                LoginWebViewActivity.EXTRA_DOMAINS,
                ArrayList(args.domains)
            )
        }
        startActivityForResult(invoke, intent, "onLoginWebViewResult")
    }

    @ActivityCallback
    private fun onLoginWebViewResult(invoke: Invoke, result: ActivityResult) {
        if (result.resultCode != Activity.RESULT_OK || result.data == null) {
            invoke.reject("Login canceled")
            return
        }
        val data = result.data!!
        val count = data.getIntExtra(LoginWebViewActivity.RESULT_COOKIE_COUNT, 0)
        val path = data.getStringExtra(LoginWebViewActivity.RESULT_SESSION_PATH) ?: ""
        invoke.resolve(JSObject().apply {
            put("cookieCount", count)
            put("sessionFilePath", path)
        })
    }

    @Command
    fun clearWebViewCookies(invoke: Invoke) {
        try {
            val cookieManager = CookieManager.getInstance()
            cookieManager.removeAllCookies(null)
            cookieManager.flush()
            val file = File(activity.filesDir, "auth/session_cookies.txt")
            if (file.exists()) file.delete()
            invoke.resolve(JSObject().apply { put("ok", true) })
        } catch (e: Throwable) {
            invoke.reject(e.message ?: e.toString())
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
