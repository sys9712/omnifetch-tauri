# 萬象流影（OmniFetch v2）

> **極致輕量、100% 本機執行、跨平台免費開源影音下載工具**
> 基於 **Rust + Tauri v2 + React 19 + Tailwind CSS v4** 重新打造，支援 **Windows / macOS / Linux / Android**。

---

## 核心特色

- **極致輕量、秒速啟動**
  - 桌面端共用意系統原生 WebView，安裝包僅 **約 4–8 MB**（較傳統跨平台繪圖引擎版體積縮小 60% 以上）；Android 採 **`arm64-v8a` 瘦身版 APK**。
  - **首次啟動自動安裝引擎**：自動下載並驗證最新版 `yt-dlp` 與靜態 `FFmpeg`/`FFprobe`，確認就緒才進入主畫面，失敗時提供一鍵重試門檻畫面。
- **100% 本機執行與隱私保護**
  - 無雲端伺服器、無遙測上傳、不經第三方轉發；本機 SQLite 記錄佇列與歷史。
- **無痛帳號驗證與 Cookie 同步（解決 Threads 429 / YouTube 會員驗證）**
  - **桌面一鍵瀏覽器同步**：直接選取本機 Chrome / Edge / Firefox / Brave / Safari / Chromium 登入狀態（`--cookies-from-browser`）。
  - **App 內建安全登入視窗（全平台）**：於軟體內建視窗登入自己帳號後一鍵同步 Cookie 至本機私有目錄（`0600` 權限），完全免裝第三方擴充套件。
  - **保留手動 `cookies.txt`**：相容標準 Netscape 格式匯入與一鍵清除。
- **日常零阻力工作流**
  - **剪貼簿智慧偵測**：切換回視窗若偵測到影音連結，頂部立即浮出提示條一鍵解析或直下。
  - **極速一鍵直下**：可跳過耗時的解析等待，直接依預設畫質或 320k MP3 排入佇列。
  - **系統匣常駐 ＋ 拖曳投遞**：關閉視窗不中斷背景下載，並支援從瀏覽器直接拖放連結進視窗。
- **零體積成本的進階引擎能力**
  - **多線程分片加速（1–8 執行緒）＋ 頻寬限速**：全速拉滿頻寬或溫柔背景限速自由切換。
  - **自動分類歸檔 ＋ 重複下載去重**：依「統一資料夾 / 依平台 / 依平台與頻道作者」整理檔案，並透過本機 Archive 避免播放清單重複抓取。
  - **播放清單智慧篩選**：關鍵字搜尋過濾、一鍵選取「最新 5 / 10 / 20 部」、全選與反選。
  - **SponsorBlock 去廣告 ＋ 章節自動切割**：支援自動移除贊助／片頭／片尾片段，或依章節自動切分為獨立音／影片檔。
  - **專業影音控制**：H.264 / VP9 / AV1 / HEVC 彩色編碼徽章篩選、自訂配對音軌、純音訊「保留原流／指定位元率轉檔 ＋ 即時 MB 估算」、字幕下載與嵌入、時間片段裁切。
- **高質感介面與診斷除錯模式**
  - **淡氳染光暈底色 ＋ 柔散陰影卡片 ＋ 五大 GUI 風格**（專業深藍 / 翡翠極簡 / 暖金工坊 / 極光紫韻 / 極簡純粹）＋ 深淺色即時切換。
  - **除錯模式（Debug Mode）**：設定頁一鍵開啟詳細日誌寫入（`omnifetch_debug.log`），提供檢視／複製／匯出至下載資料夾與清除功能。

---

## 安裝與使用指南

### 各平台下載產物（GitHub Releases）
每個版本皆為四大平台提供**唯一精簡產物**：
- **Ubuntu / Debian Linux**：`omnifetch-linux-amd64.deb`（安裝後直接於應用程式選單顯示 **「萬象流影」**）
- **Windows**：`omnifetch-windows-x64-setup.exe`（NSIS 安裝檔，自動建立桌面與開始選單捷徑 **「萬象流影」**）
- **macOS**：`omnifetch-macos.dmg`（支援繁體中文顯示名稱 **「萬象流影」**）
- **Android**：`omnifetch-android-arm64-v8a.apk`（涵蓋 99% 現代 64 位元手機的瘦身版 APK）

> **macOS 首次開啟提示**：若因未付費加入 Apple Developer 計畫而出現安全性阻擋，可執行 `xattr -cr /Applications/omnifetch.app` 後右鍵點擊「打開」。

### Threads（`threads.com` / `threads.net`）與需登入影片指南
1. 軟體內建純 Rust HTTP/2 解析器支援 Threads 公開貼文與引用影片。
2. 若遇到平台對未登入連線回傳 **HTTP 429 請求過多限制**或要求登入驗證：
   - **方法 A（最簡單）**：至 **設定 → 帳號登入與網路** 點擊 **「內建登入視窗（Threads）」**，登入後點擊「同步登入狀態」。
   - **方法 B（桌面專用）**：於 **瀏覽器同步** 下拉選單選擇目前使用的瀏覽器（如 Chrome）。
   - **方法 C**：手動匯入 Netscape 格式 `cookies.txt`。

---

## 從原始碼建置（開發者）

### 環境需求
- **Rust**：`>= 1.85`（`rustc` / `cargo`）
- **Node.js & pnpm**：Node 22 + pnpm 10+
- **Linux 系統依賴（Ubuntu 24.04）**：
  ```bash
  sudo apt-get update && sudo apt-get install -y \
    libwebkit2gtk-4.1-dev libayatana-appindicator3-dev \
    librsvg2-dev patchelf libssl-dev build-essential
  ```
- **Android 建置額外需求**：Java 17、Android SDK（API 35）、NDK、Rust target `aarch64-linux-android`

### 常用指令
```bash
# 1. 安裝前端依賴
pnpm install

# 2. 開發模式執行（桌面）
pnpm tauri dev

# 3. 驗證所有測試與靜態檢查
pnpm typecheck && pnpm test && pnpm build
cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test

# 4. 打包當前桌面原生安裝檔（如 Linux .deb / Windows .exe / macOS .dmg）
pnpm tauri build
```

---

## 授權條款

本專案依據 **GNU General Public License v3.0（GPLv3）** 開源發布，詳見 [LICENSE](LICENSE)。
請僅用於合法個人離線備份與授權允許之媒體內容下載，並遵守各影音平台之服務條款與著作權規範。
