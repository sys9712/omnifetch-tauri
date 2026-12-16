package com.omnifetch.android

import android.app.Activity
import android.content.Intent
import android.os.Bundle
import android.webkit.CookieManager
import android.webkit.WebResourceRequest
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import androidx.appcompat.app.AppCompatActivity
import java.io.File

class LoginWebViewActivity : AppCompatActivity() {

    companion object {
        const val EXTRA_URL = "login_url"
        const val EXTRA_DOMAINS = "login_domains"
        const val RESULT_COOKIE_COUNT = "cookie_count"
        const val RESULT_SESSION_PATH = "session_path"
    }

    private lateinit var webView: WebView
    private var domains: List<String> = emptyList()

    @android.annotation.SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        val targetUrl = intent.getStringExtra(EXTRA_URL) ?: "https://www.threads.com/login"
        domains = intent.getStringArrayListExtra(EXTRA_DOMAINS) ?: listOf(
            "https://www.threads.com",
            "https://www.threads.net",
            "https://www.instagram.com",
            "https://www.youtube.com",
            "https://x.com",
            "https://www.bilibili.com"
        )

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
        }

        val topBar = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            setPadding(24, 20, 24, 20)
            setBackgroundColor(0xFF0F172A.toInt())
        }

        val titleView = TextView(this).apply {
            text = "登入後點擊「完成並同步」"
            setTextColor(0xFFF8FAFC.toInt())
            textSize = 15f
            layoutParams = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)
        }

        val syncBtn = Button(this).apply {
            text = "完成並同步"
            setOnClickListener { syncAndFinish() }
        }

        val cancelBtn = Button(this).apply {
            text = "取消"
            setOnClickListener {
                setResult(Activity.RESULT_CANCELED)
                finish()
            }
        }

        topBar.addView(titleView)
        topBar.addView(cancelBtn)
        topBar.addView(syncBtn)

        val cookieManager = CookieManager.getInstance()
        cookieManager.setAcceptCookie(true)

        webView = WebView(this).apply {
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                0,
                1f
            )
            settings.javaScriptEnabled = true
            settings.domStorageEnabled = true
            settings.mixedContentMode = WebSettings.MIXED_CONTENT_COMPATIBILITY_MODE
            webViewClient = object : WebViewClient() {
                override fun shouldOverrideUrlLoading(
                    view: WebView?,
                    request: WebResourceRequest?
                ): Boolean = false
            }
        }
        cookieManager.setAcceptThirdPartyCookies(webView, true)
        webView.loadUrl(targetUrl)

        root.addView(topBar)
        root.addView(webView)
        setContentView(root)
    }

    private fun syncAndFinish() {
        val cookieManager = CookieManager.getInstance()
        cookieManager.flush()

        val sb = StringBuilder("# Netscape HTTP Cookie File\n")
        var count = 0
        val seenKeys = HashSet<String>()

        for (rawDomainUrl in domains) {
            val url = if (rawDomainUrl.startsWith("http")) rawDomainUrl else "https://$rawDomainUrl"
            val host = android.net.Uri.parse(url).host ?: continue
            val netscapeDomain = if (host.startsWith("www.")) ".${host.removePrefix("www.")}" else ".$host"
            val cookieStr = cookieManager.getCookie(url) ?: continue
            for (part in cookieStr.split(";")) {
                val eqIdx = part.indexOf('=')
                if (eqIdx <= 0) continue
                val name = part.substring(0, eqIdx).trim()
                val value = part.substring(eqIdx + 1).trim()
                if (name.isEmpty()) continue
                val dedupKey = "$netscapeDomain|$name"
                if (seenKeys.add(dedupKey)) {
                    sb.append("$netscapeDomain\tTRUE\t/\tTRUE\t0\t$name\t$value\n")
                    count++
                }
            }
        }

        val authDir = File(filesDir, "auth")
        if (!authDir.exists()) authDir.mkdirs()
        val cookieFile = File(authDir, "session_cookies.txt")
        cookieFile.writeText(sb.toString())

        val result = Intent().apply {
            putExtra(RESULT_COOKIE_COUNT, count)
            putExtra(RESULT_SESSION_PATH, cookieFile.absolutePath)
        }
        setResult(Activity.RESULT_OK, result)
        finish()
    }

    override fun onDestroy() {
        webView.destroy()
        super.onDestroy()
    }
}
