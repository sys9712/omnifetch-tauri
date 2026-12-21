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

// 5. Patch generated MainActivity.kt to forward ACTION_SEND shared links into OmniFetchAndroidPlugin
const mainActivityDir = path.join(androidRoot, 'app/src/main/java/com/omnifetch/omnifetch');
if (fs.existsSync(mainActivityDir)) {
  const mainKtPath = path.join(mainActivityDir, 'MainActivity.kt');
  if (fs.existsSync(mainKtPath)) {
    const mainKt = `package com.omnifetch.omnifetch

import android.content.Intent
import android.os.Bundle
import com.omnifetch.android.OmniFetchAndroidPlugin

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    super.onCreate(savedInstanceState)
    forwardShareIntent(intent)
  }

  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    setIntent(intent)
    forwardShareIntent(intent)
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
    console.log('Patched MainActivity.kt for Share Intent');
  }
}
