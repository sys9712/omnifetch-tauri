# 萬象流影（OmniFetch v2）Rust + Tauri v2 改版實施計畫

> **版本**：v2.0.0　|　**授權**：GNU GPLv3　|　**倉庫**：`sys9712/omnifetch-tauri`（Private）
> **目標平台**：Windows / macOS / Linux / Android（`arm64-v8a`）

---

## 1. 背景與改版目標

**萬象流影（OmniFetch）** v1 採用 Flutter 開發，雖已具備完整的影音下載與介面設計，但桌面端仍需隨附約 15–20 MB 的 Skia/Impeller 繪圖引擎，且缺少原生系統匣（System Tray）、內建登入視窗 Cookie 同步與多線程原生後端控制。

本實施計畫將 **萬象流影 v2** 全面重構為 **Rust + Tauri v2 + React 19 + TypeScript + Vite + Tailwind CSS v4** 架構，存放於全新私人倉庫 `sys9712/omnifetch-tauri`（保留原 Flutter 倉庫 `sys9712/omnifetch` 作為歷史穩定版），達成以下核心指標：

| 指標項目 | v1（Flutter） | v2（Rust + Tauri v2） | 預期改善 |
| :--- | :--- | :--- | :--- |
| **桌面安裝包體積** | ~18–20 MB（壓縮包） | **~4–8 MB（原生安裝檔）** | 縮減 60% 以上（共用系統 WebView） |
| **Android APK 體積** | 通用版 FAT APK | **`arm64-v8a` 瘦身版 APK** | 縮減 40–50% |
| **後端運行環境** | Dart VM / Isolate | **原生 Rust (`tokio` + `reqwest`)** | 零 GC 停頓、原生 HTTP/2 + Rustls |
| **帳號驗證體驗** | 手動匯入 `cookies.txt` | **一鍵瀏覽器同步 ＋ 內建登入視窗 ＋ `cookies.txt`** | 免裝第三方擴充套件 |
| **日常操作阻力** | 貼上網址 → 解析 → 下載 | **剪貼簿智慧偵測 ＋ 極速一鍵直下 ＋ 系統匣＋拖曳** | 點擊數減少 70% |
| **引擎與後製能力** | 基礎影音下載／裁切／字幕 | **多線程分片、限速、自動歸檔去重、清單篩選、SponsorBlock、章節切割** | 零體積增量釋放完整實力 |

---

## 2. 系統架構總覽

```
+-------------------------------------------------------------------------+
|               Frontend: React 19 + TypeScript + Tailwind CSS v4         |
|  - ClipboardSnifferBar (剪貼簿偵測)   - EngineGate (首次引擎驗證門檻)      |
|  - DiscoverPage (極速直下/編碼/音訊估算/清單篩選/SponsorBlock/章節/Debug)    |
|  - QueuePage (併發/限速/暫停續傳/120行Log)  - HistoryPage  - SettingsPage |
+------------------------------------+------------------------------------+
                                     | Tauri v2 IPC (invoke / emit)
+------------------------------------v------------------------------------+
|                    Rust Core Engine (src-tauri/src)                     |
|  - commands.rs / tray.rs           - queue.rs (tokio 併發排程與通知)       |
|  - auth_cookies.rs (瀏覽器同步 / 內建 WebView Cookie / Netscape 0600)    |
|  - threads_extractor.rs (reqwest HTTP/2 + HTTP 429 立即中止保護)         |
|  - ytdlp_args.rs (多線程/限速/分類歸檔/去重/SponsorBlock/章節/進度解析)    |
|  - binary_manager.rs (首次啟動下載 yt-dlp + 靜態 FFmpeg/FFprobe)         |
|  - db.rs (rusqlite bundled: settings / tasks / download_archive)        |
|  - debug_log.rs (600 行環形緩衝 + 2MB 自動輪替 Log 檔 + 敏感欄位遮罩)      |
+-----------------+----------------------------------+--------------------+
                  | Windows / macOS / Linux          | Android
+-----------------v----------------+  +--------------v--------------------+
| Desktop Native Subprocesses      |  | tauri-plugin-omnifetch-android    |
| - yt-dlp + static ffmpeg/ffprobe |  | - OmniFetchAndroidPlugin.kt       |
| - Windows CREATE_NO_WINDOW       |  | - youtubedl-android 0.17.2        |
| - System Tray & Background Keep  |  | - DownloadForegroundService.kt    |
+----------------------------------+  | - LoginWebViewActivity.kt         |
                                      | - Share Intent (ACTION_SEND)      |
                                      +-----------------------------------+
```

---

## 3. 模組拆解與檔案規劃

### 3.1 核心文件與授權資產
- `LICENSE`：GNU GPLv3 授權條款。
- `assets/app_icon.png`：藍寶石毛玻璃 App 圖示（透過 `pnpm tauri icon` 自動生成 Windows `.ico`、macOS `.icns`、Linux PNG 與 Android mipmap）。
- `README.md`、`docs/IMPLEMENTATION_PLAN.md`、`docs/DEVELOPMENT_STANDARDS.md`、`docs/PRD.md`。

### 3.2 Rust 後端模組（`src-tauri/src/`）
| 檔案 | 職責說明 |
| :--- | :--- |
| `models.rs` | 定義 `MediaInfo`、`FormatOption`、`DownloadRequest`、`DownloadTask`、`AppSettings`、`AuthCookieMode`、`FolderOrgMode`、`SponsorBlockCategory`、`GuiStyle` 等前後端契約型別 |
| `error_mapper.rs` | 定義 10 種語意錯誤碼（含優先辨識 HTTP 429 的 `RateLimited`），透過 `thiserror` 與純函式提供可測試錯誤分類 |
| `debug_log.rs` | `DebugLogService`：600 行記憶體緩衝 ＋ `<appDataDir>/logs/omnifetch_debug.log`（上限 2 MB），自動遮罩 Cookie 與敏感參數 |
| `db.rs` | 封裝 `rusqlite`（bundled）：維護 `settings`、`download_tasks` 與 `download_archive`（平台＋ID 去重紀錄） |
| `auth_cookies.rs` | 管理三合一 Cookie 驗證：桌面 `--cookies-from-browser`、App 內建登入視窗 Cookie 抽取與 `0600` 儲存、Netscape `cookies.txt` 解析 |
| `binary_manager.rs` | 桌面首次啟動下載並執行 `--version` 驗證 `yt-dlp` 與靜態 `FFmpeg`/`FFprobe`；提供更新與路徑解析 |
| `threads_extractor.rs` | 原生 `reqwest` HTTP/2 解析 `threads.com`/`threads.net`（含 `/embed`、`video_versions`、`quoted_post`、逸出 MP4 備援與 429 立即中止） |
| `ytdlp_args.rs` | 組裝 CLI 參數（多線程 `--concurrent-fragments`、限速 `--limit-rate`、自動歸檔子資料夾、去重、`--sponsorblock-remove`、`--split-chapters`）與即時進度解析 |
| `engine.rs` | 統一調度 `ThreadsExtractor`、桌面 `tokio::process`（含 Windows 隱藏主控台）與 Android 原生 Plugin 通道 |
| `queue.rs` | `tokio` 非同步併發佇列排程（1–5 併發）、暫停／續傳／重試／取消、120 行終端 Log 串流、系統通知推播 |
| `tray.rs` | 桌面系統匣建立（顯示主視窗／暫停全部／退出）與關閉視窗縮小至系統匣控制 |
| `commands.rs` / `lib.rs` | Tauri IPC Commands 註冊、插件初始化、生命週期管理 |

### 3.3 Android Tauri v2 原生外掛（`src-tauri/plugins/omnifetch-android/`）
- Rust 橋接端：`src/lib.rs`、`src/mobile.rs`、`src/desktop.rs`（空實作佔位以確保桌面與行動共用相同 API）。
- Kotlin 原生實作（`android/src/main/java/com/omnifetch/android/`）：
  - `OmniFetchAndroidPlugin.kt`：封裝 `YoutubeDL`、`FFmpeg`、`updateYoutubeDL`，安全擷取並管理錯誤。
  - `DownloadForegroundService.kt`：背景前景下載通知列（`DATA_SYNC`）＋ 下載完畢通知 `MediaScannerConnection`。
  - `LoginWebViewActivity.kt`：App 內建安全登入視窗，使用者完成登入後直接透過 Android `CookieManager` 匯出該網域 Cookie 至私有 `filesDir/auth/session_cookies.txt`。
- Gradle 打包配置（透過 `scripts/patch-android.mjs` 自動套用於 `tauri android init` 產物）：
  - 引入 `youtubedl-android:library:0.17.2` ＋ `ffmpeg:0.17.2`。
  - 設定 `abiFilters += listOf("arm64-v8a")` 與 `useLegacyPackaging = true`、`isMinifyEnabled = false`。
  - 設定繁體中文顯示名稱「萬象流影」及 `ACTION_SEND` 分享意圖攔截。

### 3.4 React 19 + TypeScript + Tailwind CSS v4 前端（`src/`）
- `src/styles/theme.css` & `src/theme/guiStyles.ts`：完整還原五大 GUI 風格（`proBlue`、`emerald`、`amberStudio`、`auroraViolet`、`monochrome`）、淡氳染雙徑向光暈 `AmbientBackdrop`、柔散陰影 `OmniCard`、WCAG-AA `CodecBadge`。
- `src/i18n/`：繁體中文與英文完整雙語切換（零硬編碼介面字串）。
- `src/components/EngineGate.tsx` & `ClipboardSnifferBar.tsx`：首次引擎門檻 ＋ 剪貼簿智慧偵測浮動條 ＋ 全視窗拖曳網址投遞區。
- `src/pages/`：
  - `DiscoverPage.tsx`：單一／批次連結、**極速一鍵直下**、響應式 `StreamTable`（寬表／窄雙行卡）、H.264 篩選、音訊原流／轉檔 MB 估算、**播放清單智慧篩選**、**SponsorBlock 去廣告與章節切割**、Debug Mode 技術細節與一鍵複製按鈕。
  - `QueuePage.tsx`：進度、速率、ETA、暫停／續傳／重試／取消、可展開終端 Log。
  - `HistoryPage.tsx`：全部／影片／音訊篩選、開啟檔案與資料夾。
  - `SettingsPage.tsx`：360px 零橫向溢出；含一般設定（含自動分類、去重、多線程分片、限速）、便利操作（剪貼簿偵測、系統匣、通知）、帳號登入與網路（一鍵瀏覽器同步、內建登入視窗、`cookies.txt`、Proxy）、外觀、引擎、除錯與診斷日誌、關於（版本 · GPLv3，無 App 更新檢查按鈕）。

---

## 4. 發布與 CI/CD 矩陣（極簡單一產物）

透過 `.github/workflows/release.yml` 自動驗證並為每個平台產出**唯一最簡可用產物**：

| Job | 執行平台 | 驗證與產物 |
| :--- | :--- | :--- |
| `test` | `ubuntu-latest` | `pnpm typecheck && pnpm test && pnpm build` + `cargo clippy --all-targets -- -D warnings` + `cargo test` |
| `build-linux` | `ubuntu-latest` | 單一產物 **`omnifetch-linux-amd64.deb`**（約 4–8 MB，內含桌面捷徑與「萬象流影」選單圖示） |
| `build-windows` | `windows-latest` | 單一產物 **`omnifetch-windows-x64-setup.exe`**（NSIS 安裝精靈，約 4–8 MB） |
| `build-macos` | `macos-latest` | 單一產物 **`omnifetch-macos.dmg`**（含 `zh-Hant.lproj/InfoPlist.strings` 本地化與 ad-hoc 簽章） |
| `build-android` | `ubuntu-latest` | 單一產物 **`omnifetch-android-arm64-v8a.apk`**（`arm64-v8a` 瘦身版 Release APK） |

---

## 5. 驗收計畫

1. **自動化測試**：Rust 後端 `cargo clippy --all-targets -- -D warnings` 零警告、`cargo test` 全數通過；前端 `pnpm typecheck && pnpm test && pnpm build` 全數通過。
2. **本機 Linux 打包驗證**：於環境執行 `pnpm tauri build --bundles deb`，確認 `.deb` 體積維持於 ~4–8 MB 級距且產物結構正確。
3. **Google Drive 文件驗證**：確認 `.md` 與 `.pdf` 雙格式共 8 份核心文件全數上傳至 `平台影音下載/` 資料夾並可正常開啟閱讀。
4. **CI 跨平台建置驗證**：推送至 `sys9712/omnifetch-tauri` 並確認 GitHub Actions 四平台建置全數成功。
