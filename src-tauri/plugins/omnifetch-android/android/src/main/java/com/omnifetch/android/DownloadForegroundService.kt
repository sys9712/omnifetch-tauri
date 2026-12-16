package com.omnifetch.android

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.media.MediaScannerConnection
import android.os.Build
import android.os.IBinder
import androidx.core.app.NotificationCompat
import app.tauri.plugin.JSObject
import com.yausername.youtubedl_android.YoutubeDL
import com.yausername.youtubedl_android.YoutubeDLRequest
import kotlinx.coroutines.CoroutineExceptionHandler
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import java.io.File
import java.util.concurrent.ConcurrentHashMap

class DownloadForegroundService : Service() {

    companion object {
        const val CHANNEL_ID = "omnifetch_downloads"
        const val NOTIFICATION_ID = 4201
        const val ACTION_START = "com.omnifetch.app.ACTION_START"
        const val ACTION_CANCEL = "com.omnifetch.app.ACTION_CANCEL"
        const val EXTRA_TASK_ID = "taskId"
        const val EXTRA_TITLE = "title"
        const val EXTRA_URL = "url"
        const val EXTRA_ARGS = "args"

        private val activeTaskIds = ConcurrentHashMap.newKeySet<String>()
        private val canceledTaskIds = ConcurrentHashMap.newKeySet<String>()

        fun startDownload(
            context: Context,
            taskId: String,
            title: String,
            url: String,
            args: ArrayList<String>
        ) {
            val intent = Intent(context, DownloadForegroundService::class.java).apply {
                action = ACTION_START
                putExtra(EXTRA_TASK_ID, taskId)
                putExtra(EXTRA_TITLE, title)
                putExtra(EXTRA_URL, url)
                putStringArrayListExtra(EXTRA_ARGS, args)
            }
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                context.startForegroundService(intent)
            } else {
                context.startService(intent)
            }
        }

        fun cancelDownload(context: Context, taskId: String) {
            canceledTaskIds.add(taskId)
            try {
                YoutubeDL.getInstance().destroyProcessById(taskId)
            } catch (_: Throwable) {}
            val intent = Intent(context, DownloadForegroundService::class.java).apply {
                action = ACTION_CANCEL
                putExtra(EXTRA_TASK_ID, taskId)
            }
            context.startService(intent)
        }
    }

    private val exceptionHandler = CoroutineExceptionHandler { _, throwable ->
        android.util.Log.e("OmniFetchService", "Uncaught service coroutine error", throwable)
    }
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO + exceptionHandler)

    override fun onCreate() {
        super.onCreate()
        ensureNotificationChannel()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ACTION_START -> {
                val taskId = intent.getStringExtra(EXTRA_TASK_ID) ?: return START_NOT_STICKY
                val title = intent.getStringExtra(EXTRA_TITLE) ?: "OmniFetch"
                val url = intent.getStringExtra(EXTRA_URL) ?: return START_NOT_STICKY
                val args = intent.getStringArrayListExtra(EXTRA_ARGS) ?: arrayListOf()

                activeTaskIds.add(taskId)
                canceledTaskIds.remove(taskId)

                val notification = buildNotification(title, 0, taskId)
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    startForeground(
                        NOTIFICATION_ID,
                        notification,
                        ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC
                    )
                } else {
                    startForeground(NOTIFICATION_ID, notification)
                }

                runDownload(taskId, title, url, args)
            }

            ACTION_CANCEL -> {
                val taskId = intent.getStringExtra(EXTRA_TASK_ID)
                if (taskId != null) {
                    canceledTaskIds.add(taskId)
                    try {
                        YoutubeDL.getInstance().destroyProcessById(taskId)
                    } catch (_: Throwable) {}
                    activeTaskIds.remove(taskId)
                }
                stopIfIdle()
            }
        }
        return START_NOT_STICKY
    }

    private fun runDownload(
        taskId: String,
        title: String,
        url: String,
        args: List<String>
    ) {
        scope.launch {
            var capturedPath: String? = null
            try {
                val request = YoutubeDLRequest(url)
                var i = 0
                while (i < args.size) {
                    val token = args[i]
                    if (token == url) {
                        i++
                        continue
                    }
                    if (token.startsWith("-") && i + 1 < args.size && !args[i + 1].startsWith("-") && args[i + 1] != url) {
                        request.addOption(token, args[i + 1])
                        i += 2
                    } else {
                        request.addOption(token)
                        i++
                    }
                }

                val response = YoutubeDL.getInstance().execute(request, taskId) { progress, etaInSeconds, line ->
                    val trimmed = line.trim()
                    if (trimmed.startsWith("OMNI_FILE|")) {
                        capturedPath = trimmed.removePrefix("OMNI_FILE|").trim()
                    }
                    val pct = progress.toInt().coerceIn(0, 100)
                    updateNotification(title, pct, taskId)
                    val obj = JSObject().apply {
                        put("taskId", taskId)
                        put("eventType", "progress")
                        put("progress", (progress.toDouble() / 100.0).coerceIn(0.0, 0.99))
                        put("eta", if (etaInSeconds > 0) "${etaInSeconds}s" else "")
                        put("line", line)
                    }
                    OmniFetchAndroidPlugin.emitProgress(obj)
                }

                if (capturedPath == null) {
                    response.out.lineSequence().forEach { line ->
                        val trimmed = line.trim()
                        if (trimmed.startsWith("OMNI_FILE|")) {
                            capturedPath = trimmed.removePrefix("OMNI_FILE|").trim()
                        }
                    }
                }

                if (canceledTaskIds.remove(taskId)) {
                    OmniFetchAndroidPlugin.emitProgress(JSObject().apply {
                        put("taskId", taskId)
                        put("eventType", "canceled")
                    })
                } else {
                    capturedPath?.let { path ->
                        if (File(path).exists()) {
                            MediaScannerConnection.scanFile(
                                applicationContext,
                                arrayOf(path),
                                null,
                                null
                            )
                        }
                    }
                    OmniFetchAndroidPlugin.emitProgress(JSObject().apply {
                        put("taskId", taskId)
                        put("eventType", "completed")
                        put("outputPath", capturedPath ?: "")
                    })
                }
            } catch (e: Throwable) {
                if (canceledTaskIds.remove(taskId)) {
                    OmniFetchAndroidPlugin.emitProgress(JSObject().apply {
                        put("taskId", taskId)
                        put("eventType", "canceled")
                    })
                } else {
                    OmniFetchAndroidPlugin.emitProgress(JSObject().apply {
                        put("taskId", taskId)
                        put("eventType", "failed")
                        put("error", e.message ?: e.toString())
                    })
                }
            } finally {
                activeTaskIds.remove(taskId)
                stopIfIdle()
            }
        }
    }

    private fun stopIfIdle() {
        if (activeTaskIds.isEmpty()) {
            stopForeground(STOP_FOREGROUND_REMOVE)
            stopSelf()
        }
    }

    private fun ensureNotificationChannel() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val channel = NotificationChannel(
                CHANNEL_ID,
                "萬象流影 下載服務",
                NotificationManager.IMPORTANCE_LOW
            )
            val manager = getSystemService(NotificationManager::class.java)
            manager.createNotificationChannel(channel)
        }
    }

    private fun updateNotification(title: String, progress: Int, taskId: String) {
        val manager = getSystemService(NotificationManager::class.java)
        manager.notify(NOTIFICATION_ID, buildNotification(title, progress, taskId))
    }

    private fun buildNotification(title: String, progress: Int, taskId: String): Notification {
        val cancelIntent = Intent(this, DownloadForegroundService::class.java).apply {
            action = ACTION_CANCEL
            putExtra(EXTRA_TASK_ID, taskId)
        }
        val cancelPendingIntent = PendingIntent.getService(
            this,
            taskId.hashCode(),
            cancelIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )

        return NotificationCompat.Builder(this, CHANNEL_ID)
            .setContentTitle(title)
            .setContentText(if (progress > 0) "$progress%" else "準備中...")
            .setSmallIcon(android.R.drawable.stat_sys_download)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setProgress(100, progress, progress == 0)
            .addAction(android.R.drawable.ic_menu_close_clear_cancel, "取消", cancelPendingIntent)
            .build()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onDestroy() {
        scope.cancel()
        super.onDestroy()
    }
}
