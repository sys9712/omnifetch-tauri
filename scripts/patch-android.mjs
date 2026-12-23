import fs from 'node:fs';
import path from 'node:path';

const androidRoot = path.resolve('src-tauri/gen/android');
if (!fs.existsSync(androidRoot)) {
  console.error('Android project not initialized. Run pnpm tauri android init --ci first.');
  process.exit(1);
}

// 1. Ensure JitPack repository is added in settings.gradle(.kts) & build.gradle(.kts)
for (const rel of ['settings.gradle', 'settings.gradle.kts', 'build.gradle', 'build.gradle.kts']) {
  const full = path.join(androidRoot, rel);
  if (!fs.existsSync(full)) continue;
  let content = fs.readFileSync(full, 'utf8');
  if (!content.includes('jitpack.io')) {
    if (content.includes('mavenCentral()')) {
      content = content.replace(
        /mavenCentral\(\)/g,
        `mavenCentral()\n        maven { url = uri("https://www.jitpack.io") }`
      );
      if (rel.endsWith('.gradle')) {
        content = content.replace(/url = uri\("https:\/\/www\.jitpack\.io"\)/g, 'url "https://www.jitpack.io"');
      }
      fs.writeFileSync(full, content, 'utf8');
      console.log(`Patched JitPack repo in ${rel}`);
    }
  }
}

// 2. Patch app/build.gradle(.kts): ABI arm64-v8a only + useLegacyPackaging + isMinifyEnabled = false
for (const rel of ['app/build.gradle.kts', 'app/build.gradle']) {
  const full = path.join(androidRoot, rel);
  if (!fs.existsSync(full)) continue;
  let content = fs.readFileSync(full, 'utf8');
  const isKts = rel.endsWith('.kts');

  if (!content.includes('abiFilters')) {
    const ndkSnippet = isKts
      ? `\n        ndk {\n            abiFilters += listOf("arm64-v8a")\n        }\n`
      : `\n        ndk {\n            abiFilters "arm64-v8a"\n        }\n`;
    content = content.replace(/defaultConfig\s*\{/, `defaultConfig {${ndkSnippet}`);
  }

  if (!content.includes('useLegacyPackaging')) {
    const pkgSnippet = isKts
      ? `\n    packaging {\n        jniLibs {\n            useLegacyPackaging = true\n        }\n    }\n`
      : `\n    packagingOptions {\n        jniLibs {\n            useLegacyPackaging true\n        }\n    }\n`;
    content = content.replace(/android\s*\{/, `android {${pkgSnippet}`);
  }

  // 關閉 Release R8 程式碼縮減／混淆（涵蓋舊版 isMinifyEnabled 與新版 AGP 9 的 optimization { enable = true }），
  // 避免 @Command 註解與 youtubedl-android 反射類別遭裁切而導致指令找不到。
  content = content.replace(/isMinifyEnabled\s*=\s*true/g, 'isMinifyEnabled = false');
  content = content.replace(/minifyEnabled\s*=\s*true/g, 'minifyEnabled = false');
  content = content.replace(/minifyEnabled\s+true/g, 'minifyEnabled false');
  content = content.replace(
    /(optimization\s*\{[^}]*?\benable\s*=\s*)true/gs,
    '$1false'
  );

  fs.writeFileSync(full, content, 'utf8');
  console.log(`Patched Android build config in ${rel}`);
}

// 2b. 雙重防護：即使未來啟用 R8，也確保保留 Tauri @Command 註解與 youtubedl-android 相依套件
const proguardPath = path.join(androidRoot, 'app/proguard-rules.pro');
if (fs.existsSync(proguardPath)) {
  let pg = fs.readFileSync(proguardPath, 'utf8');
  if (!pg.includes('com.omnifetch.android')) {
    pg += `
# OmniFetch & Tauri Plugin keep rules
-keepattributes *Annotation*,Signature,InnerClasses,EnclosingMethod
-keep class app.tauri.** { *; }
-keep class com.omnifetch.** { *; }
-keep class com.yausername.** { *; }
-keep class org.apache.commons.** { *; }
-dontwarn com.yausername.**
`;
    fs.writeFileSync(proguardPath, pg, 'utf8');
    console.log('Patched Android proguard-rules.pro');
  }
}

// 3. Patch localized Chinese app name ("萬象流影") while preserving any generated keys in default values/strings.xml
for (const [dirName, appName] of [
  ['values', 'OmniFetch'],
  ['values-zh', '萬象流影'],
  ['values-zh-rTW', '萬象流影'],
]) {
  const resDir = path.join(androidRoot, 'app/src/main/res', dirName);
  fs.mkdirSync(resDir, { recursive: true });
  const stringsPath = path.join(resDir, 'strings.xml');
  if (dirName === 'values' && fs.existsSync(stringsPath)) {
    let existing = fs.readFileSync(stringsPath, 'utf8');
    for (const key of ['app_name', 'main_activity_title']) {
      const re = new RegExp(`<string name="${key}">[^<]*</string>`);
      if (re.test(existing)) {
        existing = existing.replace(re, `<string name="${key}">${appName}</string>`);
      } else {
        existing = existing.replace(
          '</resources>',
          `    <string name="${key}">${appName}</string>\n</resources>`
        );
      }
    }
    fs.writeFileSync(stringsPath, existing, 'utf8');
  } else {
    const xml = `<?xml version="1.0" encoding="utf-8"?>
<resources>
    <string name="app_name">${appName}</string>
    <string name="main_activity_title">${appName}</string>
</resources>
`;
    fs.writeFileSync(stringsPath, xml, 'utf8');
  }
}

// 4. Patch AndroidManifest.xml with ACTION_SEND Share Intent & notifications permission
const manifestPath = path.join(androidRoot, 'app/src/main/AndroidManifest.xml');
if (fs.existsSync(manifestPath)) {
  let manifest = fs.readFileSync(manifestPath, 'utf8');
  if (!manifest.includes('android.permission.POST_NOTIFICATIONS')) {
    const internetTag = manifest.includes('android.permission.INTERNET')
      ? ''
      : '    <uses-permission android:name="android.permission.INTERNET" />\n';
    manifest = manifest.replace(
      '<application',
      `${internetTag}    <uses-permission android:name="android.permission.FOREGROUND_SERVICE" />
    <uses-permission android:name="android.permission.FOREGROUND_SERVICE_DATA_SYNC" />
    <uses-permission android:name="android.permission.POST_NOTIFICATIONS" />
    <uses-permission android:name="android.permission.WRITE_EXTERNAL_STORAGE" android:maxSdkVersion="32" />
    <uses-permission android:name="android.permission.READ_EXTERNAL_STORAGE" android:maxSdkVersion="32" />

    <application`
    );
  }
  if (!manifest.includes('android.intent.action.SEND')) {
    manifest = manifest.replace(
      '</intent-filter>',
      `</intent-filter>
            <intent-filter>
                <action android:name="android.intent.action.SEND" />
                <category android:name="android.intent.category.DEFAULT" />
                <data android:mimeType="text/plain" />
            </intent-filter>`
    );
  }
  fs.writeFileSync(manifestPath, manifest, 'utf8');
  console.log('Patched AndroidManifest.xml');
}

// 4b. 修補淺色／深色 Android 主題底色，確保系統列與啟動畫面與 App 主視覺一致不閃白
for (const [dirName, bgHex, isLightTheme] of [
  ['values', '#F3F7FD', true],
  ['values-night', '#060D1A', false],
]) {
  const resDir = path.join(androidRoot, 'app/src/main/res', dirName);
  fs.mkdirSync(resDir, { recursive: true });
  const themeXml = `<?xml version="1.0" encoding="utf-8"?>
<resources>
    <!-- 同步淺色／深色視窗底色與系統列外觀，避免 Android Edge-to-Edge 模式下啟動閃白或色塊落差 -->
    <style name="Theme.omnifetch" parent="Theme.Material3.DayNight.NoActionBar">
        <item name="android:windowBackground">${bgHex}</item>
        <item name="android:windowLightStatusBar">${isLightTheme}</item>
    </style>
</resources>
`;
  fs.writeFileSync(path.join(resDir, 'themes.xml'), themeXml, 'utf8');
}
console.log('Patched Android light/night themes.xml');

// 5. 修補 MainActivity.kt：整合 ACTION_SEND 分享連結轉發與原生 WindowInsetsCompat 安全區域內距
const mainActivityDir = path.join(androidRoot, 'app/src/main/java/com/omnifetch/omnifetch');
if (fs.existsSync(mainActivityDir)) {
  const mainKtPath = path.join(mainActivityDir, 'MainActivity.kt');
  if (fs.existsSync(mainKtPath)) {
    const mainKt = `package com.omnifetch.omnifetch

import android.content.Intent
import android.content.res.Configuration
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import android.view.View
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import com.omnifetch.android.OmniFetchAndroidPlugin

/**
 * Android 主視窗 Activity：
 * 1. 轉發外部 App 分享（ACTION_SEND）的影音網址至 OmniFetchAndroidPlugin。
 * 2. 啟用 WindowInsetsCompat 原生安全區內距，確保標題列不與時間欄重疊、底部工具列不壓在手勢條／三鍵導覽列下方。
 */
class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    super.onCreate(savedInstanceState)
    applySystemBarInsets()
    forwardShareIntent(intent)
  }

  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    setIntent(intent)
    forwardShareIntent(intent)
  }

  /**
   * 依據系統目前深淺模式同步背景色與系統列圖示對比，並將狀態列、挖孔、導覽列與軟鍵盤範圍轉為內容內距。
   * 設計思路：Android 15+（targetSdk >= 35）強制 Edge-to-Edge，且部分 WebView 版本對 CSS env(safe-area-inset-*) 回傳 0px；
   * 改於原生層對 android.R.id.content 套用 padding，可 100% 保證跨版本不重疊且底部導覽按鈕好點擊。
   */
  private fun applySystemBarInsets() {
    val isNight = (resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) ==
      Configuration.UI_MODE_NIGHT_YES
    val barBgColor = Color.parseColor(if (isNight) "#060D1A" else "#F3F7FD")

    WindowCompat.setDecorFitsSystemWindows(window, false)
    window.decorView.setBackgroundColor(barBgColor)

    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.VANILLA_ICE_CREAM) {
      @Suppress("DEPRECATION")
      window.statusBarColor = barBgColor
      @Suppress("DEPRECATION")
      window.navigationBarColor = barBgColor
    }

    val controller = WindowInsetsControllerCompat(window, window.decorView)
    controller.isAppearanceLightStatusBars = !isNight
    controller.isAppearanceLightNavigationBars = !isNight

    val contentView = findViewById<View>(android.R.id.content) ?: return
    ViewCompat.setOnApplyWindowInsetsListener(contentView) { view, windowInsets ->
      val bars = windowInsets.getInsets(
        WindowInsetsCompat.Type.systemBars() or
          WindowInsetsCompat.Type.displayCutout() or
          WindowInsetsCompat.Type.ime()
      )
      view.setPadding(bars.left, bars.top, bars.right, bars.bottom)
      WindowInsetsCompat.CONSUMED
    }
    ViewCompat.requestApplyInsets(contentView)
  }

  private fun forwardShareIntent(intent: Intent?) {
    if (intent?.action == Intent.ACTION_SEND && intent.type == "text/plain") {
      val sharedText = intent.getStringExtra(Intent.EXTRA_TEXT) ?: return
      val match = Regex("""https?://\\S+""", RegexOption.IGNORE_CASE).find(sharedText)
      if (match != null) {
        OmniFetchAndroidPlugin.setPendingSharedUrl(match.value)
      }
    }
  }
}
`;
    fs.writeFileSync(mainKtPath, mainKt, 'utf8');
    console.log('Patched MainActivity.kt for Share Intent & WindowInsets');
  }
}

