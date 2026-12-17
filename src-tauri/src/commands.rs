use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Runtime, State};

#[cfg(desktop)]
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};
#[cfg(mobile)]
use tauri_plugin_omnifetch_android::OmnifetchAndroidExt;
use tauri_plugin_opener::OpenerExt;

use crate::auth_cookies::{
    clear_session_cookies, count_session_cookies, default_domains_for_login_url,
    resolve_auth_for_request,
};
#[cfg(desktop)]
use crate::auth_cookies::{
    browser_export_cookies_path, session_cookies_path, write_netscape_cookies_file, CookieEntry,
};
use crate::db::AppDatabase;
use crate::debug_log::DebugLogService;
use crate::engine::{fetch_metadata, get_engine_status, setup_engine, update_engine};
use crate::error_mapper::EngineError;
use crate::models::{
    AppSettings, AuthCookieMode, BrowserSource, DownloadRequest, DownloadTask, EngineStatus,
    EngineUpdateResult, LoginSessionSyncResult, MediaInfo,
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
pub fn pause_task<R: Runtime>(
    app: AppHandle<R>,
    ctx: State<'_, AppContext>,
    task_id: String,
) {
    ctx.queue.pause_task(&app, &task_id);
}

#[tauri::command]
pub fn resume_task<R: Runtime>(
    app: AppHandle<R>,
    ctx: State<'_, AppContext>,
    task_id: String,
) {
    ctx.queue.resume_task(&app, &task_id);
}

#[tauri::command]
pub fn cancel_task<R: Runtime>(
    app: AppHandle<R>,
    ctx: State<'_, AppContext>,
    task_id: String,
) {
    ctx.queue.cancel_task(&app, &task_id);
}

#[tauri::command]
pub fn remove_task<R: Runtime>(
    app: AppHandle<R>,
    ctx: State<'_, AppContext>,
    task_id: String,
) {
    ctx.queue.remove_task(&app, &task_id);
}

#[tauri::command]
pub fn clear_history<R: Runtime>(app: AppHandle<R>, ctx: State<'_, AppContext>) {
    ctx.queue.clear_history(&app);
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
    settings.session_cookies_count = count_session_cookies(&ctx.app_data_dir);
    ctx.logger.set_enabled(settings.debug_mode);
    ctx.queue
        .update_preferences(settings.max_concurrent_downloads, settings.enable_notifications);
    if let Ok(mut m) = ctx.minimize_to_tray.lock() {
        *m = settings.minimize_to_tray;
    }
    ctx.db.save_settings(&settings)?;
    Ok(settings)
}

#[tauri::command]
pub async fn open_login_window<R: Runtime>(
    app: AppHandle<R>,
    ctx: State<'_, AppContext>,
    login_url: String,
) -> Result<Option<LoginSessionSyncResult>, String> {
    #[cfg(desktop)]
    {
        // 若既有登入視窗已存在，直接喚醒並導向目標登入網址
        if let Some(existing) = app.get_webview_window("omnifetch-login") {
            let _ = existing.show();
            let _ = existing.unminimize();
            let _ = existing.set_focus();
            let parsed_url: url::Url = login_url.parse().map_err(|e: url::ParseError| e.to_string())?;
            let _ = existing.navigate(parsed_url);
            return Ok(None);
        }
        let parsed_url: url::Url = login_url.parse().map_err(|e: url::ParseError| e.to_string())?;

        // 為內建安全登入視窗指定獨立且持久化的 Cookie 資料目錄與現代桌面版 User-Agent：
        // 避免 Linux WebKitGTK 預設 UA 被 Threads / Instagram / Google / X 拒絕而顯示空白頁面
        let auth_data_dir = ctx.app_data_dir.join("webview_auth");
        let _ = std::fs::create_dir_all(&auth_data_dir);

        // Linux（WebKitGTK）與 macOS（WKWebView）本質為 WebKit 核心，若偽裝成 Chrome UA 會導致
        // Meta（Threads / IG）下發 Chrome 專用腳本而空白或登入迴圈，故改用相符的 Safari WebKit UA；
        // Windows（WebView2）為 Chromium 核心則使用 Chrome UA。
        #[cfg(target_os = "windows")]
        let desktop_ua = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
        #[cfg(not(target_os = "windows"))]
        let desktop_ua = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Safari/605.1.15";

        WebviewWindowBuilder::new(&app, "omnifetch-login", WebviewUrl::External(parsed_url))
            .title("萬象流影 — 安全登入視窗（登入後請點擊 App 內的「同步登入狀態」）")
            .data_directory(auth_data_dir)
            .user_agent(desktop_ua)
            .inner_size(520.0, 740.0)
            .visible(true)
            .focused(true)
            .center()
            .build()
            .map_err(|e| e.to_string())?;
        Ok(None)
    }

    #[cfg(mobile)]
    {
        let domains = default_domains_for_login_url(&login_url)
            .into_iter()
            .map(str::to_string)
            .collect();
        let res = app
            .omnifetch_android()
            .open_login_webview(tauri_plugin_omnifetch_android::models::OpenLoginWebViewArgs {
                url: login_url,
                domains,
            })
            .map_err(|e| e.to_string())?;

        // Ensure cookie mode switches to InAppWebView automatically once synced
        let mut settings = load_or_default_settings(&ctx);
        settings.auth_cookie_mode = AuthCookieMode::InAppWebView;
        settings.session_cookies_count = res.cookie_count;
        let _ = ctx.db.save_settings(&settings);

        Ok(Some(LoginSessionSyncResult {
            cookie_count: res.cookie_count,
            session_file_path: res.session_file_path,
        }))
    }
}

#[tauri::command]
pub async fn sync_login_window_cookies<R: Runtime>(
    app: AppHandle<R>,
    ctx: State<'_, AppContext>,
    login_url: String,
) -> Result<LoginSessionSyncResult, String> {
    #[cfg(desktop)]
    {
        let Some(win) = app.get_webview_window("omnifetch-login") else {
            return Err("請先開啟「內建登入視窗」並完成帳號登入後，再點擊同步。".into());
        };
        let mut entries = Vec::new();
        for domain_url in default_domains_for_login_url(&login_url) {
            if let Ok(parsed) = domain_url.parse::<url::Url>() {
                if let Ok(cookies) = win.cookies_for_url(parsed) {
                    for c in cookies {
                        entries.push(CookieEntry {
                            domain: c.domain().unwrap_or("threads.com").to_string(),
                            path: c.path().unwrap_or("/").to_string(),
                            secure: c.secure().unwrap_or(true),
                            http_only: c.http_only().unwrap_or(false),
                            expires: 0,
                            name: c.name().to_string(),
                            value: c.value().to_string(),
                        });
                    }
                }
            }
        }
        let path = session_cookies_path(&ctx.app_data_dir);
        let count = write_netscape_cookies_file(&path, &entries)?;
        let _ = win.close();

        let mut settings = load_or_default_settings(&ctx);
        settings.auth_cookie_mode = AuthCookieMode::InAppWebView;
        settings.session_cookies_count = count;
        let _ = ctx.db.save_settings(&settings);
        ctx.logger.log("AUTH", &format!("Synced {count} session cookies from in-app login window"));

        Ok(LoginSessionSyncResult {
            cookie_count: count,
            session_file_path: path.to_string_lossy().into_owned(),
        })
    }

    #[cfg(mobile)]
    {
        let _ = (app, ctx, login_url);
        Err("Use open_login_window directly on Android".into())
    }
}

#[tauri::command]
pub async fn sync_browser_cookies<R: Runtime>(
    app: AppHandle<R>,
    ctx: State<'_, AppContext>,
    browser: BrowserSource,
) -> Result<LoginSessionSyncResult, String> {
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
        let (mut count, mut last_stderr) =
            run_ytdlp_browser_export(&ytdlp, browser.as_ytdlp_flag(), &export_path).await?;

        if count == 0 && !is_permission_or_keychain_error(&last_stderr) {
            for profile in find_secondary_browser_profiles(browser) {
                let spec = format!("{}:{profile}", browser.as_ytdlp_flag());
                let (c, err) = run_ytdlp_browser_export(&ytdlp, &spec, &export_path).await?;
                if c > 0 {
                    count = c;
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

        let mut settings = load_or_default_settings(&ctx);
        settings.auth_cookie_mode = AuthCookieMode::BrowserSync;
        settings.browser_source = browser;
        let _ = ctx.db.save_settings(&settings);

        ctx.logger.log(
            "AUTH",
            &format!("Browser sync ({}) cached {} cookies", browser.as_ytdlp_flag(), count),
        );

        Ok(LoginSessionSyncResult {
            cookie_count: count,
            session_file_path: export_path.to_string_lossy().into_owned(),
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
    #[cfg(mobile)]
    {
        let _ = app.omnifetch_android().clear_webview_cookies();
    }
    #[cfg(desktop)]
    let _ = app;
    clear_session_cookies(&ctx.app_data_dir)?;
    let mut settings = load_or_default_settings(&ctx);
    settings.session_cookies_count = 0;
    if settings.auth_cookie_mode == AuthCookieMode::InAppWebView {
        settings.auth_cookie_mode = AuthCookieMode::None;
    }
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
pub fn export_debug_logs(ctx: State<'_, AppContext>, target_dir: String) -> Result<Option<String>, String> {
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
    use crate::models::{
        AudioFormat, FilenameTemplate, FolderOrgMode, GuiStyle, ThemeMode, VideoContainer,
    };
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
            session_cookies_count: 0,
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
    s.session_cookies_count = count_session_cookies(&ctx.app_data_dir);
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
        content
            .lines()
            .filter(|l| {
                let t = l.trim();
                !t.is_empty() && (!t.starts_with('#') || t.starts_with("#HttpOnly_"))
            })
            .count()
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
            if p.is_dir() && name.starts_with("Profile ") && p.join("Cookies").exists() {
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
            "macOS 鑰匙圈（Keychain）拒絕或無法解密 {name} Cookie：若系統跳出取用「Chrome Safe Storage」詢問框請點「允許／永遠允許」；或建議直接改用 macOS 原生「App 內建安全登入視窗」／Firefox。"
        );
    }

    if lower.contains("operation not permitted") || lower.contains("permission") {
        return format!(
            "系統權限不足，無法讀取 {name} Cookie：請於 macOS「系統設定 → 隱私權與安全性 → 完全磁碟取用權限」授權萬象流影後重試，或改用「App 內建安全登入視窗」。"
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

        let perm_err = "PermissionError: [Errno 1] Operation not permitted: '.../Cookies.binarycookies'";
        assert!(is_permission_or_keychain_error(perm_err));
        let perm_msg = format_browser_sync_error(BrowserSource::Safari, perm_err);
        assert!(perm_msg.contains("完全磁碟取用權限"));
    }
}
