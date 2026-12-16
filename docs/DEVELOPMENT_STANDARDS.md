# 萬象流影（OmniFetch v2）核心開發規範

> 本規範適用於 **`sys9712/omnifetch-tauri`** 全體程式碼、外掛模組、測試與 CI/CD 流程。所有貢獻與改版提交皆須嚴格遵守。

---

## 1. 安全、合規與授權紅線（最高優先）

1. **開源授權合規（GNU GPLv3）**
   - 專案採 **GNU GPLv3** 開源授權，所有原始碼須保留完整授權標頭與 `LICENSE` 檔案。
   - 不得引入與 GPLv3 不相容的專有閉源 SDK。
2. **100% 本機執行與零遙測（Zero Telemetry）**
   - 所有網址解析、影音下載、FFmpeg 轉檔、SQLite 歷史與日誌儲存**必須 100% 於使用者裝置本機執行**。
   - 嚴禁私設後端中繼伺服器、遙測收集端點或上傳任何使用者 URL／檔案紀錄。
3. **禁止繞過存取控制或偽裝爬蟲身分**
   - 嚴禁實作任何繞過 DRM、付費牆、驗證碼（CAPTCHA）或系統權限檢查的邏輯。
   - 嚴禁偽裝成搜尋引擎爬蟲（如 `Googlebot`）或對受 `HTTP 429` 限流的目標站點進行高頻暴力重試；遇 `429` 必須**立即中止重試**並明確引導使用者透過本人登入或調整連線。
4. **憑證與 Cookie 最小權限保護**
   - App 內建登入視窗所同步之會話 Cookie 僅寫入應用程式私有目錄（如 `<appDataDir>/auth/session_cookies.txt`），於 Unix 系統強制設定檔案權限 **`0600`**。
   - `DebugLogService` 與所有錯誤訊息**嚴禁記錄任何 Cookie 明文、Session Token 或完整 Auth Header**；日誌僅能出現布林旗標（如 `has_cookies=true`）。

---

## 2. Rust 後端開發規範（`src-tauri/`）

1. **編譯期零警告政策**
   - 合併前必須通過 `cargo clippy --all-targets -- -D warnings`，不允許任何 Clippy 警告或未使用的程式碼。
2. **禁止 `unwrap()` 與 `expect()` 進入執行路徑**
   - 正式執行路徑（`commands`、`engine`、`queue`、`threads_extractor`、`db`、`auth_cookies`）**全面禁止使用 `.unwrap()` 或無保護的索引存取**；一律回傳 `Result<T, EngineError>` 並以 `thiserror` 定義結構化錯誤。
   - 僅單元測試（`#[cfg(test)]`）允許使用 `unwrap()` / `expect()`。
3. **跨平台條件編譯隔離（`desktop` vs `mobile`）**
   - 僅桌面平台存在的模組（`binary_manager.rs`、`tray.rs`、系統行程執行、瀏覽器 Cookie 讀取、桌面多視窗 WebView Cookie 同步）**必須嚴格標註 `#[cfg(desktop)]`**。
   - Android 專屬外掛呼叫須標註 `#[cfg(mobile)]` 並具備清晰 IPC 契約，確保 `cargo check` 在桌面與 `aarch64-linux-android` 雙目標皆可通過。
4. **執行檔體積控制**
   - `Cargo.toml` Release Profile 固定啟用 `opt-level = "s"`、`lto = true`、`codegen-units = 1`、`strip = true`、`panic = "abort"`。
   - 避免引入龐大未必要 Crate；HTTP 統一使用 `reqwest`（`rustls-tls`，不依賴系統 OpenSSL 動態庫），SQLite 統一使用 `rusqlite`（`bundled`）。
5. **非同步與狀態管理規範**
   - 跨執行緒共享狀態使用 `tokio::sync`（異步鎖）或短生命週期的 `std::sync::Mutex`（絕不在 `.await` 期間持有 `std::sync::MutexGuard`）。
   - Windows 衍生子行程（`yt-dlp` / `ffmpeg`）必須設定 `CREATE_NO_WINDOW`（`0x08000000`），避免彈出黑框視窗。
   - 暫停／取消旗標必須於 `_start_task` 重新啟動時顯式清除，防止續傳任務被誤判為靜默忽略。

---

## 3. 前端 React 19 + TypeScript + Tailwind CSS v4 規範（`src/`）

1. **型別安全（Strict TypeScript）**
   - `tsconfig.json` 開啟 `"strict": true`、`"noUnusedLocals": true`、`"noUnusedParameters": true`。
   - **禁止使用 `any` 型別**（包含 `as any`）；所有 Tauri IPC 回傳資料必須對應 `src/types.ts` 明確介面。
   - 在非 Tauri 環境（單元測試或瀏覽器開發預覽）中，`src/api/tauri.ts` 須提供安全降級與完整可測試介面。
2. **多語系零硬編碼（i18n）**
   - 所有對使用者顯示的文字（標題、按鈕、提示、錯誤訊息、Log 動作標籤）一律集中於 `src/i18n/zh-TW.ts` 與 `src/i18n/en.ts`。
   - **禁止於 TSX 元件中寫死介面文字**。
3. **無 App 版本檢查原則**
   - 依產品決議，「關於」頁面僅顯示應用程式版本與 `GNU GPLv3` 授權資訊，**不得包含「檢查 App 新版本」按鈕**（僅保留 `yt-dlp` 下載引擎更新）。

---

## 4. 統一 Design System 與 UI 視覺規範

1. **品牌與命名規則**
   - 繁體中文顯示名稱：**「萬象流影」**（桌面捷徑、視窗標題、Android 名稱、macOS 本地化名稱）。
   - 英文顯示與執行檔名稱：**`OmniFetch`** / **`omnifetch`**（Linux/macOS/Windows/Android 安裝檔與二進位名稱一律維持英文）。
   - App 圖示統一由 `assets/app_icon.png` 藍寶石毛玻璃圖示衍生。
2. **五大 GUI 風格（`GuiStyle`）與語意 Token**
   | 風格代號 | 名稱 | Seed Color | 卡片圓角 (`r`) | 控制項圓角 (`0.8r`) |
   | :--- | :--- | :--- | :---: | :---: |
   | `proBlue`（預設） | 專業深藍 | `#2563EB` | `10px` | `8px` |
   | `emerald` | 翡翠極簡 | `#059669` | `16px` | `12.8px` |
   | `amberStudio` | 暖金工坊 | `#D97706` | `12px` | `9.6px` |
   | `auroraViolet` | 極光紫韻 | `#7C3AED` | `14px` | `11.2px` |
| `monochrome` | 極簡純粹 | `#475569` | `6px` | `4.8px` |
3. **淡氳染與柔散陰影美學**
   - 主畫布底層必須配置 `AmbientBackdrop`（依當前 `GuiStyle` 與明暗主題呈現雙徑向柔和光暈）。
   - 所有卡片元件統一採用 `OmniCard`（細微透亮邊框 ＋ 雙層擴散柔陰影），避免生硬的預設邊界。
4. **編碼徽章 WCAG-AA 對比度**
   - `CodecBadge` 固定使用高對比雙色系色票區分 `H.264`（藍）、`VP9`（紫）、`AV1`（綠）、`HEVC`（橘）、`Opus`（青）、`AAC`（琥珀）。
   - 所有技術指標（解析度、位元率、預估 MB、速率、ETA、路徑、Log 內容）必須套用 `font-mono` 等寬字體以利垂直對齊。
5. **響應式斷點與 360px 零溢出鐵則**
   - `500px`：串流表格 ↔ 雙行卡片切換。
   - `720px`：手機底部導覽列 ↔ 桌面左側 `NavigationRail` 切換。
   - `900px`：解析結果單欄 ↔ 雙欄工作區切換。
   - 所有頁面在 **360px 窄螢幕手機**下必須無任何水平捲動條或文字截斷溢位。

---

## 5. Android 原生層規範（`tauri-plugin-omnifetch-android`）

1. **單一架構極致瘦身**
   - 僅編譯 **`arm64-v8a`**（涵蓋現代絕大多數 64 位元 Android 裝置），不打包 `armeabi-v7a`、`x86` 與 `x86_64`。
   - `build.gradle.kts` 必須啟用 `jniLibs.useLegacyPackaging = true` 以正確掛載 Python 與 FFmpeg `.so` 執行檔，並設定 `isMinifyEnabled = false` 避免 R8 誤刪 `youtubedl-android` 反射類別。
2. **協程保護與前景服務**
   - 所有 Kotlin `Dispatchers.IO` 協程必須配置 `CoroutineExceptionHandler` 與 `try/catch (e: Throwable)`。
   - 下載任務須執行於 `DownloadForegroundService`（`FOREGROUND_SERVICE_TYPE_DATA_SYNC`），完成後呼叫 `MediaScannerConnection.scanFile` 立即更新系統相簿／音樂庫。

---

## 6. 測試、Git 提交與 CI 規範

1. **測試門檻（提交前必跑）**
   - 後端：`cargo clippy --all-targets -- -D warnings && cargo test`
   - 前端：`pnpm typecheck && pnpm test && pnpm build`
   - 必測核心覆蓋：`ErrorMapper`（含 HTTP 429）、`YtDlpArgsBuilder`（多線程／限速／歸檔／SponsorBlock／章節）、`ThreadsExtractor`（JSON / `/embed` / `quoted_post` / 逸出 MP4 / Netscape Cookies）、`AppDatabase` 去重、前端音訊容量估算／播放清單篩選／EngineGate／SettingsPage。
2. **Conventional Commits**
   - 提交格式：`<type>(<scope>): <subject>`（如 `feat(auth): add in-app login WebView cookie sync`、`fix(threads): abort immediately on HTTP 429`、`docs(prd): update v2 specification`）。
3. **唯一精簡 CI 產物**
   - GitHub Actions 僅發布 `.deb`、`setup.exe`、`.dmg` 與 `arm64-v8a.apk`，確保維護清晰與下載直覺。
