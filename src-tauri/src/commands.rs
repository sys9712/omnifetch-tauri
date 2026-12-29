use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Runtime, State};

#[cfg(mobile)]
use tauri_plugin_omnifetch_android::OmnifetchAndroidExt;
use tauri_plugin_opener::OpenerExt;

use crate::auth_cookies::{
    analyze_browser_sync_cookies, analyze_netscape_cookies, clear_browser_sync_cookies,
    count_browser_sync_cookies, detect_installed_browsers, normalize_and_import_cookies_text,
    resolve_auth_for_request,
};
#[cfg(desktop)]
use crate::auth_cookies::{
    browser_export_cookies_path, probe_browser_profiles, stage_cookies_database, BrowserProbeError,
};
#[cfg(target_os = "macos")]
use crate::auth_cookies::export_macos_chromium_cookies_native;
use crate::db::AppDatabase;
use crate::debug_log::DebugLogService;
use crate::engine::{fetch_metadata, get_engine_status, setup_engine, update_engine};
use crate::error_mapper::EngineError;
use crate::models::{
    AppSettings, AudioFormat, AudioStrategy, AuthCookieMode, BrowserCookieSyncResult,
    BrowserProfileInfo, BrowserSource, CookieDomainStats, DetectedBrowserInfo, DownloadMode,
    DownloadRequest, DownloadTask, EngineStatus, EngineUpdateResult, FilenameTemplate,
    FolderOrgMode, GuiStyle, ImportCookiesResult, MediaInfo, ThemeMode, VideoContainer,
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

/// 匯入使用者直接貼上的 Cookie 文字（支援 Netscape `cookies.txt` 或原始 `Cookie:` Header）。
///
/// 用途說明：解決 Android 沙盒無法直接讀取瀏覽器資料庫及檔案選擇器回傳 `content://` URI 無法直接讀取的痛點。
///
/// 設計思路：委派 `auth_cookies::normalize_and_import_cookies_text` 轉換並寫入 `<app_data_dir>/auth/imported_cookies.txt`，
/// 同時自動將 `settings.auth_cookie_mode` 切換為 `CookiesFile` 並保存設定至 SQLite。
///
/// 使用方式：前端傳入 `{ text, defaultDomain }`，回傳 `ImportCookiesResult { path, stats }`。
#[tauri::command]
pub fn import_cookies_text(
    ctx: State<'_, AppContext>,
    text: String,
    default_domain: String,
) -> Result<ImportCookiesResult, String> {
    let (path, stats) =
        normalize_and_import_cookies_text(&text, &default_domain, &ctx.app_data_dir)?;
    let mut settings = load_or_default_settings(&ctx);
    settings.auth_cookie_mode = AuthCookieMode::CookiesFile;
    settings.cookies_file_path = path.clone();
    ctx.db.save_settings(&settings)?;
    ctx.logger.log(
        "AUTH",
        &format!(
            "Imported pasted cookies (total={}, threads={}, ig={}, yt={}, x={}, bili={})",
            stats.total, stats.threads, stats.instagram, stats.youtube, stats.x_twitter, stats.bilibili
        ),
    );
    Ok(ImportCookiesResult { path, stats })
}

/// 列出指定瀏覽器本機探勘到的所有有效設定檔（Profile），若權限不足則回傳明確的 macOS TCC 引導說明。
///
/// 用途說明：供設定頁渲染 Profile 下拉選單，並即時呈現實際探勘到的 Chrome / Beta / Canary 設定檔名稱。
///
/// 設計思路：直接呼叫 `auth_cookies::probe_browser_profiles`，將 `BrowserProbeError` 映射為繁體中文指引。
///
/// 使用方式：傳入 `BrowserSource`，回傳 `Vec<BrowserProfileInfo>`。
#[tauri::command]
pub fn list_browser_profiles(browser: BrowserSource) -> Result<Vec<BrowserProfileInfo>, String> {
    #[cfg(desktop)]
    {
        probe_browser_profiles(browser).map_err(|e| format_probe_error(browser, &e))
    }
    #[cfg(mobile)]
    {
        let _ = browser;
        Ok(vec![])
    }
}

/// 一鍵開啟 macOS「系統設定 → 隱私權與安全性 → 完全磁碟取用權限」頁面。
///
/// 用途說明：當偵測到 macOS TCC 阻擋讀取 Chrome / Safari Cookie 資料庫時，協助使用者快速授權。
///
/// 設計思路：僅於 macOS 呼叫系統 `open` 指令開啟對應 Privacy URL scheme。
///
/// 使用方式：由設定頁錯誤診斷區塊的權限引導按鈕觸發。
#[tauri::command]
pub fn open_macos_privacy_settings() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles")
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    {
        Err("僅支援 macOS 系統".into())
    }
}

/// 同步本機瀏覽器 Cookie 並寫入快取檔，回傳總筆數、命中的 Profile 與各平臺分佈統計。
///
/// 用途說明：根治 macOS 上 `yt-dlp` 將權限不足、鎖檔或 `Network/Cookies` 路徑差異誤報為「找不到資料庫」的問題。
///
/// 設計思路：
/// 1. 先由 Rust 主動探勘瀏覽器資料夾與 `Local State`（含 Chrome Beta / Canary / 自訂名稱設定檔），精確區分 `PermissionDenied` 與 `NotInstalled`。
/// 2. 針對 Chromium 系列將來源 `Cookies` 安全快照至暫存目錄 `auth/browser_stage/Cookies`，避開背景鎖檔並避免誤讀 `Safe Browsing Cookies`。
/// 3. 先執行 `yt-dlp --cookies-from-browser`，若 macOS 仍失敗或回傳 0 筆，自動切換為 macOS 原生 Keychain + Rust AES-128-CBC 解密備援。
/// 4. 寫入成功後立即統計各站（Threads、IG、YouTube、X、Bilibili）筆數並寫回設定。
///
/// 使用方式：傳入 `BrowserSource` 與選填之 `profile_path`（空字串或 `None` 表自動依序探勘）。
#[tauri::command]
pub async fn sync_browser_cookies<R: Runtime>(
    app: AppHandle<R>,
    ctx: State<'_, AppContext>,
    browser: BrowserSource,
    profile_path: Option<String>,
) -> Result<BrowserCookieSyncResult, String> {
    let _ = app;
    #[cfg(desktop)]
    {
        let Some(ytdlp) = crate::binary_manager::resolve_ytdlp_path(&ctx.app_data_dir) else {
            return Err("yt-dlp not ready".into());
        };
        let export_path = browser_export_cookies_path(&ctx.app_data_dir);
        let stage_dir = ctx.app_data_dir.join("auth").join("browser_stage");
        if let Some(parent) = export_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }

        // 移除舊的匯出檔，避免讀取到過期快取
        let _ = std::fs::remove_file(&export_path);

        // 步驟 1：由 Rust 主動探勘真實 Profile 路徑並精確區分 TCC 權限不足與未安裝
        let probed_profiles = match probe_browser_profiles(browser) {
            Ok(list) => list,
            Err(probe_err) => {
                let msg = format_probe_error(browser, &probe_err);
                ctx.logger.log(
                    "AUTH",
                    &format!(
                        "Browser probe ({}) failed: {:?} -> {}",
                        browser.as_ytdlp_flag(),
                        probe_err,
                        msg
                    ),
                );
                return Err(msg);
            }
        };

        let requested_profile = profile_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());

        let target_profiles: Vec<BrowserProfileInfo> = if let Some(req) = requested_profile {
            let matched: Vec<BrowserProfileInfo> = probed_profiles
                .iter()
                .filter(|p| p.profile_path == req || p.cookies_db_path == req || p.id == req)
                .cloned()
                .collect();
            if matched.is_empty() {
                probed_profiles
            } else {
                matched
            }
        } else {
            probed_profiles
        };

        ctx.logger.log(
            "AUTH",
            &format!(
                "Browser probe ({}) found {} candidate profile(s): {}",
                browser.as_ytdlp_flag(),
                target_profiles.len(),
                target_profiles
                    .iter()
                    .map(|p| format!("{}[{}]={}", p.browser_channel, p.id, p.cookies_db_path))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        );

        let is_chromium = matches!(
            browser,
            BrowserSource::Chrome
                | BrowserSource::Edge
                | BrowserSource::Brave
                | BrowserSource::Chromium
        );

        let mut count = 0usize;
        let mut used_profile = String::new();
        let mut last_stderr = String::new();

        // 步驟 2：依優先順序嘗試每個候選設定檔
        for profile in &target_profiles {
            if is_chromium {
                let staged_db = match stage_cookies_database(
                    std::path::Path::new(&profile.cookies_db_path),
                    &stage_dir,
                ) {
                    Ok(p) => p,
                    Err(err) => {
                        ctx.logger.log(
                            "AUTH",
                            &format!(
                                "Stage DB failed for {} ({}): {}",
                                profile.browser_channel, profile.id, err
                            ),
                        );
                        last_stderr = err;
                        if is_permission_or_keychain_error(&last_stderr) {
                            break;
                        }
                        continue;
                    }
                };

                // 方法 1：優先使用扁平快照目錄呼叫 yt-dlp，避免 WAL 鎖檔與誤讀副檔
                let spec = format!("{}:{}", browser.as_ytdlp_flag(), stage_dir.to_string_lossy());
                let (ytdlp_count, ytdlp_err) =
                    run_ytdlp_browser_export(&ytdlp, &spec, &export_path).await?;
                if ytdlp_count > 0 {
                    count = ytdlp_count;
                    used_profile = format!("{} · {}", profile.browser_channel, profile.display_name);
                    break;
                }
                if !ytdlp_err.is_empty() {
                    ctx.logger.log(
                        "AUTH",
                        &format!(
                            "yt-dlp export yielded 0 for {} ({}): {}",
                            profile.browser_channel, profile.id, ytdlp_err
                        ),
                    );
                    last_stderr = ytdlp_err;
                }

                // 方法 2（macOS 原生備援）：由主程式透過 security 指令與純 Rust AES-128-CBC 直接解密
                #[cfg(target_os = "macos")]
                {
                    match export_macos_chromium_cookies_native(
                        browser,
                        &profile.browser_channel,
                        &staged_db,
                        &export_path,
                    ) {
                        Ok(native_count) if native_count > 0 => {
                            ctx.logger.log(
                                "AUTH",
                                &format!(
                                    "Native macOS decrypt succeeded for {} ({}): {} cookies",
                                    profile.browser_channel, profile.id, native_count
                                ),
                            );
                            count = native_count;
                            used_profile = format!(
                                "{} · {} (native)",
                                profile.browser_channel, profile.display_name
                            );
                            break;
                        }
                        Ok(_) => {}
                        Err(native_err) => {
                            ctx.logger.log(
                                "AUTH",
                                &format!(
                                    "Native macOS decrypt failed for {} ({}): {}",
                                    profile.browser_channel, profile.id, native_err
                                ),
                            );
                            if !native_err.is_empty() {
                                last_stderr = native_err;
                            }
                        }
                    }
                }
                #[cfg(not(target_os = "macos"))]
                let _ = staged_db;
            } else {
                // Firefox / Safari：直接傳遞對應設定檔路徑，失敗時再嘗試預設旗標
                let spec = if matches!(browser, BrowserSource::Safari) {
                    format!("{}:{}", browser.as_ytdlp_flag(), profile.cookies_db_path)
                } else {
                    format!("{}:{}", browser.as_ytdlp_flag(), profile.profile_path)
                };
                let (c1, err1) = run_ytdlp_browser_export(&ytdlp, &spec, &export_path).await?;
                if c1 > 0 {
                    count = c1;
                    used_profile = profile.display_name.clone();
                    break;
                }
                if !err1.is_empty() {
                    last_stderr = err1;
                }
                let (c2, err2) =
                    run_ytdlp_browser_export(&ytdlp, browser.as_ytdlp_flag(), &export_path).await?;
                if c2 > 0 {
                    count = c2;
                    used_profile = profile.display_name.clone();
                    break;
                }
                if !err2.is_empty() {
                    last_stderr = err2;
                }
            }

            if is_permission_or_keychain_error(&last_stderr) {
                break;
            }
        }

        // 步驟 3：清理暫存 SQLite 快照目錄，避免殘留敏感資料副本
        let _ = std::fs::remove_dir_all(&stage_dir);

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

        // 步驟 4：解析匯出結果並計算各站分佈統計
        let stats = analyze_browser_sync_cookies(&ctx.app_data_dir);
        let mut settings = load_or_default_settings(&ctx);
        settings.auth_cookie_mode = AuthCookieMode::BrowserSync;
        settings.browser_source = browser;
        if let Some(req) = requested_profile {
            settings.browser_profile = req.to_string();
        }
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
        let _ = (ctx, browser, profile_path);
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
    #[cfg(mobile)]
    {
        app.omnifetch_android()
            .open_local_path(tauri_plugin_omnifetch_android::models::OpenLocalPathArgs { path })
            .map_err(|e| e.to_string())
    }
    #[cfg(desktop)]
    {
        app.opener()
            .open_path(path, None::<String>)
            .map_err(|e| e.to_string())
    }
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
            browser_profile: String::new(),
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

/// 將主動探勘瀏覽器設定檔之 `BrowserProbeError` 轉為可對應排除步驟的繁體中文說明。
///
/// 用途說明：在呼叫 `yt-dlp` 前即準確告訴使用者是「macOS 權限被擋」、「未安裝」還是「尚未登入建立 Cookies 檔」。
#[cfg(desktop)]
fn format_probe_error(browser: BrowserSource, err: &BrowserProbeError) -> String {
    let name = browser.as_ytdlp_flag();
    match err {
        BrowserProbeError::PermissionDenied { path } => format!(
            "系統權限不足，macOS 阻擋讀取 {name} Cookie 資料庫（{path}）：請於「系統設定 → 隱私權與安全性 → 完全磁碟取用權限」授權萬象流影並重啟 App 後重試，或改用「Firefox」／匯入 cookies.txt。"
        ),
        BrowserProbeError::NotInstalled { scanned_dirs } => {
            if scanned_dirs.is_empty() {
                format!("未偵測到 {name} 瀏覽器，請確認已安裝並登入後重試。")
            } else {
                format!(
                    "未偵測到 {name} 瀏覽器資料目錄（已掃描：{}），請確認已安裝並至少開啟一次該瀏覽器，或切換其他瀏覽器。",
                    scanned_dirs.join("、")
                )
            }
        }
        BrowserProbeError::NoCookiesDb { browser_dir } => format!(
            "已找到 {name} 目錄（{browser_dir}），但其中尚未建立有效的 Cookie 資料庫；請確認已開啟 {name} 並登入網站後再同步。"
        ),
    }
}

#[cfg(any(desktop, test))]
fn is_permission_or_keychain_error(stderr: &str) -> bool {
    let lower = stderr.to_lowercase();
    lower.contains("keychain")
        || lower.contains("keyring")
        || lower.contains("safe storage")
        || lower.contains("operation not permitted")
        || lower.contains("permissiondenied")
        || lower.contains("permission")
        || lower.contains("failed to decrypt")
}

/// 依據 `yt-dlp` 或 macOS 原生解密備援實際回傳之錯誤訊息產生可對應排除步驟的繁體中文說明。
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

    if lower.contains("operation not permitted")
        || lower.contains("permissiondenied")
        || lower.contains("permission")
    {
        return format!(
            "系統權限不足，無法讀取 {name} Cookie：請於 macOS「系統設定 → 隱私權與安全性 → 完全磁碟取用權限」授權萬象流影並重啟 App 後重試，或改用「Firefox」與 cookies.txt。"
        );
    }

    if lower.contains("could not find") && lower.contains("cookies database") {
        return format!(
            "yt-dlp 無法從快照讀取 {name} Cookie 資料庫（若於 macOS，請檢查「完全磁碟取用權限」是否已授權萬象流影，或確認該設定檔已登入網站）。"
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

        let probe_perm = BrowserProbeError::PermissionDenied {
            path: "/Users/me/Library/Application Support/Google/Chrome/Default/Cookies".into(),
        };
        let probe_msg = format_probe_error(BrowserSource::Chrome, &probe_perm);
        assert!(probe_msg.contains("完全磁碟取用權限"));
        assert!(probe_msg.contains("Google/Chrome/Default/Cookies"));
    }
}
