use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Runtime, State};

#[cfg(mobile)]
use tauri_plugin_omnifetch_android::OmnifetchAndroidExt;
use tauri_plugin_opener::OpenerExt;

use crate::auth_cookies::{
    analyze_browser_sync_cookies, analyze_netscape_cookies, clear_browser_sync_cookies,
    count_browser_sync_cookies, detect_installed_browsers, resolve_auth_for_request,
};
#[cfg(desktop)]
use crate::auth_cookies::browser_export_cookies_path;
use crate::db::AppDatabase;
use crate::debug_log::DebugLogService;
use crate::engine::{fetch_metadata, get_engine_status, setup_engine, update_engine};
use crate::error_mapper::EngineError;
use crate::models::{
    AppSettings, AudioFormat, AudioStrategy, AuthCookieMode, BrowserCookieSyncResult,
    BrowserSource, CookieDomainStats, DetectedBrowserInfo, DownloadMode, DownloadRequest,
    DownloadTask, EngineStatus, EngineUpdateResult, FilenameTemplate, FolderOrgMode, GuiStyle,
    MediaInfo, ThemeMode, VideoContainer,
};
use crate::queue::DownloadQueueManager;

pub struct AppContext {
    pub db: Arc<AppDatabase>,
    pub queue: DownloadQueueManager,
    pub logger: DebugLogService,
    pub app_data_dir: PathBuf,
    pub default_download_dir: String,
    pub minimize_to_tray: std::sync::Mutex<bool>,
}

#[tauri::command]
pub async fn check_engine_status<R: Runtime>(
    app: AppHandle<R>,
    ctx: State<'_, AppContext>,
) -> Result<EngineStatus, String> {
    Ok(get_engine_status(&app, &ctx.app_data_dir).await)
}

#[tauri::command]
pub async fn setup_engine_cmd<R: Runtime>(
    app: AppHandle<R>,
    ctx: State<'_, AppContext>,
) -> Result<EngineStatus, EngineError> {
    setup_engine(&app, &ctx.app_data_dir).await
}

#[tauri::command]
pub async fn update_engine_cmd<R: Runtime>(
    app: AppHandle<R>,
    ctx: State<'_, AppContext>,
    current_version: Option<String>,
) -> Result<EngineUpdateResult, EngineError> {
    update_engine(&app, &ctx.app_data_dir, current_version.as_deref()).await
}

#[tauri::command]
pub async fn fetch_metadata_cmd<R: Runtime>(
    app: AppHandle<R>,
    ctx: State<'_, AppContext>,
    url: String,
) -> Result<MediaInfo, EngineError> {
    let settings = load_or_default_settings(&ctx);
    let auth = resolve_auth_for_request(&settings, &ctx.app_data_dir);
    let proxy = settings.proxy_url.trim();
    let proxy_opt = if proxy.is_empty() { None } else { Some(proxy) };

    fetch_metadata(
        &app,
        &ctx.app_data_dir,
        &url,
        auth.cookies_file.as_deref(),
        auth.cookies_from_browser.map(|b| b.as_ytdlp_flag()),
        proxy_opt,
        &ctx.logger,
    )
    .await
}

#[tauri::command]
pub async fn enqueue_downloads<R: Runtime>(
    app: AppHandle<R>,
    ctx: State<'_, AppContext>,
    mut requests: Vec<DownloadRequest>,
) -> Result<Vec<DownloadTask>, String> {
    let settings = load_or_default_settings(&ctx);
    let auth = resolve_auth_for_request(&settings, &ctx.app_data_dir);
    for req in &mut requests {
        if req.output_dir.trim().is_empty() {
            req.output_dir = settings.download_dir.clone();
        }
        if req.cookies_file.is_none() {
            req.cookies_file = auth.cookies_file.clone();
        }
        if req.cookies_from_browser.is_none() {
            req.cookies_from_browser = auth.cookies_from_browser;
        }
        if req.proxy_url.is_none() && !settings.proxy_url.trim().is_empty() {
            req.proxy_url = Some(settings.proxy_url.clone());
        }
    }
    Ok(ctx.queue.enqueue_many(&app, requests))
}

#[tauri::command]
pub fn get_tasks(ctx: State<'_, AppContext>) -> Vec<DownloadTask> {
    ctx.queue.list_tasks()
}

#[tauri::command]
pub fn pause_task<R: Runtime>(app: AppHandle<R>, ctx: State<'_, AppContext>, task_id: String) {
    ctx.queue.pause_task(&app, &task_id);
}

#[tauri::command]
pub fn resume_task<R: Runtime>(app: AppHandle<R>, ctx: State<'_, AppContext>, task_id: String) {
    ctx.queue.resume_task(&app, &task_id);
}

#[tauri::command]
pub fn cancel_task<R: Runtime>(app: AppHandle<R>, ctx: State<'_, AppContext>, task_id: String) {
    ctx.queue.cancel_task(&app, &task_id);
}

#[tauri::command]
pub fn remove_task<R: Runtime>(app: AppHandle<R>, ctx: State<'_, AppContext>, task_id: String) {
    ctx.queue.remove_task(&app, &task_id);
}

#[tauri::command]
pub fn clear_history<R: Runtime>(app: AppHandle<R>, ctx: State<'_, AppContext>) {
    ctx.queue.clear_history(&app);
}

/// 清除下載佇列中已失敗或已取消的任務項目（保留歷史紀錄與執行中項目）。
///
/// 用途說明：提供佇列頁一鍵整理畫面功能。
/// 設計思路：直接轉呼叫 `DownloadQueueManager::clear_finished_queue`。
/// 使用方式：前端呼叫 `invoke('clear_finished_queue')`。
#[tauri::command]
pub fn clear_finished_queue<R: Runtime>(app: AppHandle<R>, ctx: State<'_, AppContext>) {
    ctx.queue.clear_finished_queue(&app);
}

#[tauri::command]
pub fn get_settings(ctx: State<'_, AppContext>) -> AppSettings {
    load_or_default_settings(&ctx)
}

#[tauri::command]
pub fn save_settings(
    ctx: State<'_, AppContext>,
    mut settings: AppSettings,
) -> Result<AppSettings, String> {
    if settings.download_dir.trim().is_empty() {
        settings.download_dir = ctx.default_download_dir.clone();
    }
    settings.browser_cookies_count = count_browser_sync_cookies(&ctx.app_data_dir);
    ctx.logger.set_enabled(settings.debug_mode);
    ctx.queue
        .update_preferences(settings.max_concurrent_downloads, settings.enable_notifications);
    if let Ok(mut m) = ctx.minimize_to_tray.lock() {
        *m = settings.minimize_to_tray;
    }
    ctx.db.save_settings(&settings)?;
    Ok(settings)
}

/// 偵測本機已安裝的主流瀏覽器與對應設定檔（Profile）數量。
///
/// 用途說明：讓設定頁明確標示目前系統可用瀏覽器，減少使用者誤選未安裝瀏覽器造成錯誤。
/// 設計思路：委派 `auth_cookies::detect_installed_browsers` 進行純本機目錄檢查。
/// 使用方式：前端於進入設定頁或開啟認證區時呼叫 `invoke('detect_browsers')`。
#[tauri::command]
pub fn detect_browsers() -> Vec<DetectedBrowserInfo> {
    detect_installed_browsers()
}

/// 取得目前設定下有效的 Cookie 各平臺分佈統計。
///
/// 用途說明：於重新啟動後打開設定頁時，立即恢復顯示 Threads / IG / YouTube / X / Bilibili 筆數。
/// 設計思路：依 `auth_cookie_mode` 讀取瀏覽器快取檔或指定的 `cookies.txt` 檔案計算。
/// 使用方式：前端呼叫 `invoke('get_cookie_domain_stats')`。
#[tauri::command]
pub fn get_cookie_domain_stats(ctx: State<'_, AppContext>) -> CookieDomainStats {
    let settings = load_or_default_settings(&ctx);
    match settings.auth_cookie_mode {
        AuthCookieMode::BrowserSync => analyze_browser_sync_cookies(&ctx.app_data_dir),
        AuthCookieMode::CookiesFile => {
            let trimmed = settings.cookies_file_path.trim();
            if trimmed.is_empty() {
                CookieDomainStats::default()
            } else if let Ok(content) = std::fs::read_to_string(trimmed) {
                analyze_netscape_cookies(&content)
            } else {
                CookieDomainStats::default()
            }
        }
        AuthCookieMode::None => CookieDomainStats::default(),
    }
}

/// 自動掃描下載目錄尋找最新匯出的合法 `cookies.txt` 檔案。
///
/// 用途說明：讓使用者不必手動開啟檔案總管即可一鍵套用剛從瀏覽器匯出的 Cookie。
/// 設計思路：檢查程式預設下載目錄與系統 Downloads 目錄，驗證內容符合 Netscape 格式後回傳路徑。
/// 使用方式：前端點擊「自動偵測 Downloads 中的 cookies.txt」時呼叫。
#[tauri::command]
pub fn scan_downloads_cookies_txt(ctx: State<'_, AppContext>) -> Option<String> {
    let settings = load_or_default_settings(&ctx);
    crate::auth_cookies::scan_downloads_cookies_txt(&settings.download_dir)
}

/// 解析並驗證指定路徑的 `cookies.txt` 檔案，回傳各平臺分佈統計。
///
/// 用途說明：支援拖放或手動選擇 `cookies.txt` 後立即顯示各站有效筆數與格式驗證結果。
/// 設計思路：讀取指定檔案內容交由 `analyze_netscape_cookies` 解析；若有效筆數為 0 則回傳錯誤提示。
/// 使用方式：傳入檔案絕對路徑，回傳 `CookieDomainStats`。
#[tauri::command]
pub fn analyze_cookies_file(path: String) -> Result<CookieDomainStats, String> {
    let content = std::fs::read_to_string(path.trim()).map_err(|e| e.to_string())?;
    let stats = analyze_netscape_cookies(&content);
    if stats.total == 0 {
        return Err("檔案中未偵測到有效的 Netscape HTTP Cookie 格式紀錄。".into());
    }
    Ok(stats)
}

/// 同步本機瀏覽器 Cookie 並寫入快取檔，回傳總筆數、命中的 Profile 與各平臺分佈統計。
///
/// 用途說明：透過 `yt-dlp --cookies-from-browser` 抽取本機 Chrome / Edge / Firefox / Brave / Safari Cookie。
/// 設計思路：
/// 1. 優先抽取預設 Profile，若 0 筆且非鑰匙圈或權限錯誤，自動依序試探 `Profile 1..N`。
/// 2. 寫入成功後立即統計各站（Threads、IG、YouTube、X、Bilibili）筆數並寫回設定。
/// 3. 若 macOS 出現鑰匙圈拒存取或權限不足，回傳明確可執行的排除指引。
/// 使用方式：傳入 `BrowserSource`，回傳 `BrowserCookieSyncResult`。
#[tauri::command]
pub async fn sync_browser_cookies<R: Runtime>(
    app: AppHandle<R>,
    ctx: State<'_, AppContext>,
    browser: BrowserSource,
) -> Result<BrowserCookieSyncResult, String> {
    let _ = app;
    #[cfg(desktop)]
    {
        let Some(ytdlp) = crate::binary_manager::resolve_ytdlp_path(&ctx.app_data_dir) else {
            return Err("yt-dlp not ready".into());
        };
        let export_path = browser_export_cookies_path(&ctx.app_data_dir);
        if let Some(parent) = export_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }

        // 移除舊的匯出檔，避免讀取到過期快取
        let _ = std::fs::remove_file(&export_path);

        // 步驟 1：先嘗試預設瀏覽器設定檔；若為 0 筆且未觸發系統權限拒絕，再自動偵測次要 Profile（如 Profile 1/2）
        let mut used_profile = String::from("Default");
        let (mut count, mut last_stderr) =
            run_ytdlp_browser_export(&ytdlp, browser.as_ytdlp_flag(), &export_path).await?;

        if count == 0 && !is_permission_or_keychain_error(&last_stderr) {
            for profile in find_secondary_browser_profiles(browser) {
                let spec = format!("{}:{profile}", browser.as_ytdlp_flag());
                let (c, err) = run_ytdlp_browser_export(&ytdlp, &spec, &export_path).await?;
                if c > 0 {
                    count = c;
                    used_profile = profile;
                    break;
                }
                if !err.is_empty() {
                    last_stderr = err;
                }
                if is_permission_or_keychain_error(&last_stderr) {
                    break;
                }
            }
        }

        if count == 0 {
            ctx.logger.log(
                "AUTH",
                &format!(
                    "Browser sync ({}) yielded 0 cookies: {}",
                    browser.as_ytdlp_flag(),
                    last_stderr
                ),
            );
            return Err(format_browser_sync_error(browser, &last_stderr));
        }

        // 步驟 2：解析匯出結果並計算各站分佈統計
        let stats = analyze_browser_sync_cookies(&ctx.app_data_dir);
        let mut settings = load_or_default_settings(&ctx);
        settings.auth_cookie_mode = AuthCookieMode::BrowserSync;
        settings.browser_source = browser;
        settings.browser_cookies_count = count;
        let _ = ctx.db.save_settings(&settings);

        ctx.logger.log(
            "AUTH",
            &format!(
                "Browser sync ({}:{}) cached {} cookies (threads={}, ig={}, yt={}, x={}, bili={})",
                browser.as_ytdlp_flag(),
                used_profile,
                count,
                stats.threads,
                stats.instagram,
                stats.youtube,
                stats.x_twitter,
                stats.bilibili
            ),
        );

        Ok(BrowserCookieSyncResult {
            cookie_count: count,
            session_file_path: export_path.to_string_lossy().into_owned(),
            used_profile,
            stats,
        })
    }
    #[cfg(mobile)]
    {
        let _ = (ctx, browser);
        Err("Browser sync is desktop only".into())
    }
}

#[tauri::command]
pub async fn clear_login_cookies<R: Runtime>(
    app: AppHandle<R>,
    ctx: State<'_, AppContext>,
) -> Result<(), String> {
    let _ = app;
    clear_browser_sync_cookies(&ctx.app_data_dir)?;
    let mut settings = load_or_default_settings(&ctx);
    settings.browser_cookies_count = 0;
    let _ = ctx.db.save_settings(&settings);
    Ok(())
}

#[tauri::command]
pub fn get_debug_log_path(ctx: State<'_, AppContext>) -> String {
    ctx.logger.get_log_path()
}

#[tauri::command]
pub fn read_debug_logs(ctx: State<'_, AppContext>) -> String {
    ctx.logger.read_recent_logs(40_000)
}

#[tauri::command]
pub fn export_debug_logs(
    ctx: State<'_, AppContext>,
    target_dir: String,
) -> Result<Option<String>, String> {
    ctx.logger.export_to_dir(&target_dir)
}

#[tauri::command]
pub fn clear_debug_logs(ctx: State<'_, AppContext>) -> Result<(), String> {
    ctx.logger.clear_logs()
}

#[tauri::command]
pub fn open_local_path<R: Runtime>(app: AppHandle<R>, path: String) -> Result<(), String> {
    app.opener()
        .open_path(path, None::<String>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn is_desktop_platform() -> bool {
    cfg!(desktop)
}

#[tauri::command]
pub fn consume_shared_url<R: Runtime>(app: AppHandle<R>) -> Option<String> {
    #[cfg(mobile)]
    {
        app.omnifetch_android().consume_shared_url().ok().flatten()
    }
    #[cfg(desktop)]
    {
        let _ = app;
        None
    }
}

#[tauri::command]
pub fn report_mobile_progress<R: Runtime>(
    app: AppHandle<R>,
    ctx: State<'_, AppContext>,
    payload: serde_json::Value,
) {
    ctx.queue.handle_mobile_progress_event(&app, payload);
}

pub fn load_or_default_settings(ctx: &AppContext) -> AppSettings {
    let mut s = ctx
        .db
        .load_settings(&ctx.default_download_dir)
        .ok()
        .flatten()
        .unwrap_or(AppSettings {
            download_dir: ctx.default_download_dir.clone(),
            max_concurrent_downloads: 2,
            concurrent_fragments: 4,
            rate_limit: String::new(),
            default_video_container: VideoContainer::Mp4,
            default_audio_format: AudioFormat::Mp3,
            filename_template: FilenameTemplate::Title,
            folder_org_mode: FolderOrgMode::Flat,
            // 預設允許重複下載（skip_duplicates = false），方便隨時重新抓取不同畫質或音訊
            skip_duplicates: false,
            auth_cookie_mode: AuthCookieMode::None,
            browser_source: BrowserSource::Chrome,
            cookies_file_path: String::new(),
            browser_cookies_count: 0,
            auto_sync_browser_cookies: true,
            auto_open_folder_on_complete: false,
            preferred_download_mode: DownloadMode::Video,
            preferred_audio_strategy: AudioStrategy::Transcode,
            preferred_audio_bitrate_kbps: 192,
            preferred_h264_only: false,
            proxy_url: String::new(),
            gui_style: GuiStyle::ProBlue,
            theme_mode: ThemeMode::System,
            locale_code: None,
            enable_notifications: true,
            minimize_to_tray: cfg!(desktop),
            clipboard_auto_detect: true,
            auto_check_engine_update: true,
            debug_mode: false,
        });
    s.browser_cookies_count = count_browser_sync_cookies(&ctx.app_data_dir);
    s
}

/// 執行 `yt-dlp --cookies-from-browser <spec> --cookies <export_path>` 抽取本機瀏覽器 Cookie，
/// 並回傳成功寫入的有效 Cookie 筆數與標準錯誤輸出（用於診斷 macOS Keychain 或權限問題）。
#[cfg(desktop)]
async fn run_ytdlp_browser_export(
    ytdlp: &std::path::Path,
    browser_spec: &str,
    export_path: &std::path::Path,
) -> Result<(usize, String), String> {
    let mut cmd = tokio::process::Command::new(ytdlp);
    cmd.args([
        "--ignore-errors",
        "--cookies-from-browser",
        browser_spec,
        "--cookies",
        &export_path.to_string_lossy(),
        "--skip-download",
        "https://www.threads.com/",
    ]);
    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(0x08000000);
    }
    let out = cmd.output().await.map_err(|e| e.to_string())?;
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();

    let count = if let Ok(content) = std::fs::read_to_string(export_path) {
        analyze_netscape_cookies(&content).total
    } else {
        0
    };
    Ok((count, stderr))
}

/// 偵測除預設 `Default` 外之次要瀏覽器設定檔資料夾（例如 `Profile 1`、`Profile 2`）。
/// 用途：若使用者主要在 Chrome 第二設定檔登入網站，預設只讀 `Default` 會回傳 0 筆或遺漏登入狀態。
#[cfg(desktop)]
fn find_secondary_browser_profiles(browser: BrowserSource) -> Vec<String> {
    let Some(home) = dirs::home_dir() else {
        return vec![];
    };

    #[cfg(target_os = "macos")]
    let base_dir = match browser {
        BrowserSource::Chrome => Some(home.join("Library/Application Support/Google/Chrome")),
        BrowserSource::Edge => Some(home.join("Library/Application Support/Microsoft Edge")),
        BrowserSource::Brave => {
            Some(home.join("Library/Application Support/BraveSoftware/Brave-Browser"))
        }
        BrowserSource::Chromium => Some(home.join("Library/Application Support/Chromium")),
        _ => None,
    };

    #[cfg(target_os = "linux")]
    let base_dir = match browser {
        BrowserSource::Chrome => Some(home.join(".config/google-chrome")),
        BrowserSource::Edge => Some(home.join(".config/microsoft-edge")),
        BrowserSource::Brave => Some(home.join(".config/BraveSoftware/Brave-Browser")),
        BrowserSource::Chromium => Some(home.join(".config/chromium")),
        _ => None,
    };

    #[cfg(target_os = "windows")]
    let base_dir = std::env::var_os("LOCALAPPDATA").and_then(|local| {
        let root = PathBuf::from(local);
        match browser {
            BrowserSource::Chrome => Some(root.join("Google/Chrome/User Data")),
            BrowserSource::Edge => Some(root.join("Microsoft/Edge/User Data")),
            BrowserSource::Brave => Some(root.join("BraveSoftware/Brave-Browser/User Data")),
            BrowserSource::Chromium => Some(root.join("Chromium/User Data")),
            _ => None,
        }
    });

    let Some(dir) = base_dir else {
        return vec![];
    };
    let Ok(entries) = std::fs::read_dir(dir) else {
        return vec![];
    };
    let mut profiles: Vec<String> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let p = entry.path();
            if p.is_dir()
                && name.starts_with("Profile ")
                && (p.join("Cookies").exists() || p.join("Network").join("Cookies").exists())
            {
                Some(name)
            } else {
                None
            }
        })
        .collect();
    profiles.sort();
    profiles
}

#[cfg(any(desktop, test))]
fn is_permission_or_keychain_error(stderr: &str) -> bool {
    let lower = stderr.to_lowercase();
    lower.contains("keychain")
        || lower.contains("keyring")
        || lower.contains("safe storage")
        || lower.contains("operation not permitted")
        || lower.contains("permission")
        || lower.contains("failed to decrypt")
}

/// 依據 `yt-dlp` 實際回傳之錯誤訊息產生可對應排除步驟的繁體中文說明。
#[cfg(any(desktop, test))]
fn format_browser_sync_error(browser: BrowserSource, stderr: &str) -> String {
    let name = browser.as_ytdlp_flag();
    let lower = stderr.to_lowercase();

    if lower.contains("keychain")
        || lower.contains("keyring")
        || lower.contains("safe storage")
        || lower.contains("user interaction is not allowed")
        || lower.contains("failed to decrypt")
    {
        return format!(
            "macOS 鑰匙圈（Keychain）拒絕或無法解密 {name} Cookie：若系統跳出取用「Chrome Safe Storage」詢問框請點「允許／永遠允許」；或建議一鍵切換至「Firefox」（免鑰匙圈解密）或匯入 cookies.txt。"
        );
    }

    if lower.contains("operation not permitted") || lower.contains("permission") {
        return format!(
            "系統權限不足，無法讀取 {name} Cookie：請於 macOS「系統設定 → 隱私權與安全性 → 完全磁碟取用權限」授權萬象流影後重試，或改用「Firefox」與 cookies.txt。"
        );
    }

    if lower.contains("could not find") && lower.contains("cookies database") {
        return format!(
            "找不到 {name} 的 Cookie 資料庫，請確認已安裝並登入該瀏覽器（若為多重設定檔，請先切換到主要設定檔）。"
        );
    }

    let summary = stderr
        .lines()
        .rev()
        .find(|l| {
            let t = l.trim();
            !t.is_empty() && !t.starts_with("WARNING:")
        })
        .map(str::trim)
        .unwrap_or("");

    if summary.is_empty() {
        format!("未能從 {name} 讀取到 Cookie（請確認該瀏覽器已登入或先關閉瀏覽器視窗後重試）")
    } else {
        format!("未能從 {name} 讀取到 Cookie（{summary}）")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_macos_keychain_and_permission_sync_errors() {
        let keychain_err = "ERROR: Failed to decrypt with keyring: Chrome Safe Storage";
        assert!(is_permission_or_keychain_error(keychain_err));
        let msg = format_browser_sync_error(BrowserSource::Chrome, keychain_err);
        assert!(msg.contains("Keychain"));

        let perm_err =
            "PermissionError: [Errno 1] Operation not permitted: '.../Cookies.binarycookies'";
        assert!(is_permission_or_keychain_error(perm_err));
        let perm_msg = format_browser_sync_error(BrowserSource::Safari, perm_err);
        assert!(perm_msg.contains("完全磁碟取用權限"));
    }
}
