use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use crate::models::{
    AppSettings, AuthCookieMode, BrowserProfileInfo, BrowserSource, CookieDomainStats,
    DetectedBrowserInfo,
};

#[derive(Debug, Clone)]
pub struct ResolvedAuth {
    pub cookies_file: Option<String>,
    pub cookies_from_browser: Option<BrowserSource>,
}

/// 取得本機瀏覽器同步 Cookie 匯出暫存檔路徑。
///
/// 用途說明：集中管理由 `yt-dlp --cookies-from-browser` 產生的 Netscape Cookie 檔案位置。
///
/// 設計思路：置於 App 專屬資料目錄的 `auth/` 子資料夾，便於重複使用、統計與清除。
///
/// 使用方式：傳入 `app_data_dir`，回傳完整 `PathBuf`。
pub fn browser_export_cookies_path(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join("auth").join("browser_sync_cookies.txt")
}

/// 取得舊版內建視窗工作階段 Cookie 檔路徑（僅用於升級清理殘留檔案）。
fn legacy_session_cookies_path(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join("auth").join("session_cookies.txt")
}

/// 根據目前使用者設定解析下載與解析請求應附帶的 Cookie 驗證資訊。
///
/// 用途說明：統一對接 `yt-dlp` 與 `threads_extractor`，決定採用瀏覽器快取檔或外部 `cookies.txt`。
///
/// 設計思路：
/// 1. `None` 模式不傳送任何 Cookie。
/// 2. `BrowserSync` 模式（桌面限定）優先使用已同步的暫存檔，同時保留瀏覽器旗標作即時備援。
/// 3. `CookiesFile` 模式讀取使用者指定的淨文字 Cookie 路徑。
///
/// 使用方式：傳入全域 `AppSettings` 與 `app_data_dir`，回傳 `ResolvedAuth`。
pub fn resolve_auth_for_request(settings: &AppSettings, app_data_dir: &Path) -> ResolvedAuth {
    match settings.auth_cookie_mode {
        AuthCookieMode::None => ResolvedAuth {
            cookies_file: None,
            cookies_from_browser: None,
        },
        AuthCookieMode::BrowserSync => {
            #[cfg(desktop)]
            {
                let synced = browser_export_cookies_path(app_data_dir);
                ResolvedAuth {
                    cookies_file: if synced.exists() {
                        Some(synced.to_string_lossy().into_owned())
                    } else {
                        None
                    },
                    cookies_from_browser: Some(settings.browser_source),
                }
            }
            #[cfg(mobile)]
            {
                let _ = app_data_dir;
                ResolvedAuth {
                    cookies_file: None,
                    cookies_from_browser: None,
                }
            }
        }
        AuthCookieMode::CookiesFile => {
            let trimmed = settings.cookies_file_path.trim();
            ResolvedAuth {
                cookies_file: if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed.to_string())
                },
                cookies_from_browser: None,
            }
        }
    }
}

/// 計算本機已同步之瀏覽器 Cookie 暫存檔的有效筆數。
///
/// 用途說明：供設定讀取與儲存時回報目前快取的 Cookie 總數量。
///
/// 設計思路：呼叫 `analyze_browser_sync_cookies` 並回傳 `total`，確保計數口徑一致。
///
/// 使用方式：傳入 `app_data_dir`，檔案不存在或不可讀時回傳 0。
pub fn count_browser_sync_cookies(app_data_dir: &Path) -> usize {
    analyze_browser_sync_cookies(app_data_dir).total
}

/// 讀取並統計本機瀏覽器同步 Cookie 檔在各主要影音社群網域的分佈筆數。
///
/// 用途說明：於設定頁面顯示各平臺已取得的有效 Cookie 筆數，方便判斷是否需要補充登入。
///
/// 設計思路：檔案不存在時回傳全 0 統計；存在時委派 `analyze_netscape_cookies` 逐行歸類。
///
/// 使用方式：傳入 `app_data_dir`，回傳 `CookieDomainStats`。
pub fn analyze_browser_sync_cookies(app_data_dir: &Path) -> CookieDomainStats {
    let path = browser_export_cookies_path(app_data_dir);
    let Ok(content) = fs::read_to_string(path) else {
        return CookieDomainStats::default();
    };
    analyze_netscape_cookies(&content)
}

/// 解析 Netscape 格式 Cookie 文字並依目標平臺網域進行分類統計。
///
/// 用途說明：讓前端在同步瀏覽器 Cookie 或載入 `cookies.txt` 後，立即呈現各站有效憑證數。
///
/// 設計思路：
/// 1. 保留 `#HttpOnly_` 前綴的有效列並略過一般註解列與欄位不足的格式錯誤列。
/// 2. 依第 1 欄網域比對 Threads、Instagram、YouTube/Google、X/Twitter 與 Bilibili。
///
/// 使用方式：傳入完整 Netscape Cookie 檔案內容字串，回傳 `CookieDomainStats`。
pub fn analyze_netscape_cookies(content: &str) -> CookieDomainStats {
    let mut stats = CookieDomainStats::default();
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let normalized = line.strip_prefix("#HttpOnly_").unwrap_or(line);
        if normalized.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = normalized.split('\t').collect();
        if parts.len() < 7 {
            continue;
        }
        let domain = parts[0].trim().trim_start_matches('.').to_lowercase();
        let name = parts[5].trim();
        if domain.is_empty() || name.is_empty() {
            continue;
        }

        stats.total += 1;
        if domain == "threads.com"
            || domain.ends_with(".threads.com")
            || domain == "threads.net"
            || domain.ends_with(".threads.net")
        {
            stats.threads += 1;
        } else if domain == "instagram.com" || domain.ends_with(".instagram.com") {
            stats.instagram += 1;
        } else if domain == "youtube.com"
            || domain.ends_with(".youtube.com")
            || domain == "google.com"
            || domain.ends_with(".google.com")
        {
            stats.youtube += 1;
        } else if domain == "x.com"
            || domain.ends_with(".x.com")
            || domain == "twitter.com"
            || domain.ends_with(".twitter.com")
        {
            stats.x_twitter += 1;
        } else if domain == "bilibili.com" || domain.ends_with(".bilibili.com") {
            stats.bilibili += 1;
        }
    }
    stats
}

pub fn parse_netscape_cookies(content: &str, allowed_domains: &[&str]) -> Option<String> {
    let mut pairs: BTreeMap<String, String> = BTreeMap::new();
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let normalized = line.strip_prefix("#HttpOnly_").unwrap_or(line);
        if normalized.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = normalized.split('\t').collect();
        if parts.len() < 7 {
            continue;
        }
        let domain = parts[0].to_lowercase();
        let domain = domain.trim_start_matches('.');
        let name = parts[5].trim();
        let value = parts[6].trim();
        if name.is_empty() {
            continue;
        }
        let matches = allowed_domains
            .iter()
            .any(|d| domain == *d || domain.ends_with(&format!(".{d}")));
        if matches {
            pairs.insert(name.to_string(), value.to_string());
        }
    }

    if pairs.is_empty() {
        return None;
    }
    Some(
        pairs
            .into_iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("; "),
    )
}

/// 清除已同步的瀏覽器 Cookie 暫存檔及舊版內建登入視窗遺留資料。
///
/// 用途說明：提供使用者一鍵重置已快取的登入憑證與歷史 WebView 殘留檔。
///
/// 設計思路：依序刪除 `browser_sync_cookies.txt`、舊版 `session_cookies.txt` 與 `webview_auth/` 目錄。
///
/// 使用方式：傳入 `app_data_dir`，回傳執行結果。
pub fn clear_browser_sync_cookies(app_data_dir: &Path) -> Result<(), String> {
    let exported = browser_export_cookies_path(app_data_dir);
    if exported.exists() {
        fs::remove_file(exported).map_err(|e| e.to_string())?;
    }
    let legacy_session = legacy_session_cookies_path(app_data_dir);
    if legacy_session.exists() {
        let _ = fs::remove_file(legacy_session);
    }
    let legacy_webview_dir = app_data_dir.join("webview_auth");
    if legacy_webview_dir.exists() {
        let _ = fs::remove_dir_all(legacy_webview_dir);
    }
    Ok(())
}

/// 探勘本機瀏覽器設定檔與 Cookie 資料庫時可能遭遇的明確錯誤分類。
///
/// 用途說明：將 macOS 隱私權限拒絕（TCC `EPERM`）、尚未安裝瀏覽器與資料夾無 Cookie 檔精確拆開，
/// 避免一律誤報為「找不到 Cookie 資料庫」。
///
/// 設計思路：區分 `NotInstalled`、`PermissionDenied` 與 `NoCookiesDb`，供命令層產生可執行的引導訊息。
///
/// 使用方式：由 `probe_browser_profiles` 與 `probe_chromium_profiles` 回傳。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BrowserProbeError {
    NotInstalled { scanned_dirs: Vec<String> },
    PermissionDenied { path: String },
    NoCookiesDb { browser_dir: String },
}

/// 依據作業系統回傳指定瀏覽器所有可能的使用者資料根目錄（含 Beta / Canary / Dev 版本）。
///
/// 用途說明：讓設定檔探勘與瀏覽器偵測共用同一份跨平台路徑表，涵蓋非穩定版 Chrome 頻道。
///
/// 設計思路：每個項目包含 `(頻道顯示名稱, User Data 目錄路徑)`；Safari 與行動端回傳空清單。
///
/// 使用方式：傳入 `BrowserSource`，回傳依優先順序排列的候選目錄清單。
pub fn candidate_browser_user_data_dirs(browser: BrowserSource) -> Vec<(&'static str, PathBuf)> {
    #[cfg(not(desktop))]
    {
        let _ = browser;
        return vec![];
    }

    #[cfg(desktop)]
    {
        let Some(home) = dirs::home_dir() else {
            return vec![];
        };

        #[cfg(target_os = "macos")]
        {
            match browser {
                BrowserSource::Chrome => vec![
                    ("Chrome", home.join("Library/Application Support/Google/Chrome")),
                    (
                        "Chrome Beta",
                        home.join("Library/Application Support/Google/Chrome Beta"),
                    ),
                    (
                        "Chrome Canary",
                        home.join("Library/Application Support/Google/Chrome Canary"),
                    ),
                    (
                        "Chrome Dev",
                        home.join("Library/Application Support/Google/Chrome Dev"),
                    ),
                ],
                BrowserSource::Edge => vec![
                    (
                        "Edge",
                        home.join("Library/Application Support/Microsoft Edge"),
                    ),
                    (
                        "Edge Beta",
                        home.join("Library/Application Support/Microsoft Edge Beta"),
                    ),
                ],
                BrowserSource::Brave => vec![
                    (
                        "Brave",
                        home.join("Library/Application Support/BraveSoftware/Brave-Browser"),
                    ),
                    (
                        "Brave Beta",
                        home.join("Library/Application Support/BraveSoftware/Brave-Browser-Beta"),
                    ),
                ],
                BrowserSource::Chromium => {
                    vec![("Chromium", home.join("Library/Application Support/Chromium"))]
                }
                _ => vec![],
            }
        }

        #[cfg(target_os = "linux")]
        {
            match browser {
                BrowserSource::Chrome => vec![
                    ("Chrome", home.join(".config/google-chrome")),
                    ("Chrome Beta", home.join(".config/google-chrome-beta")),
                ],
                BrowserSource::Edge => vec![
                    ("Edge", home.join(".config/microsoft-edge")),
                    ("Edge Beta", home.join(".config/microsoft-edge-beta")),
                ],
                BrowserSource::Brave => vec![
                    ("Brave", home.join(".config/BraveSoftware/Brave-Browser")),
                    (
                        "Brave Beta",
                        home.join(".config/BraveSoftware/Brave-Browser-Beta"),
                    ),
                ],
                BrowserSource::Chromium => vec![
                    ("Chromium", home.join(".config/chromium")),
                    ("Chromium Snap", home.join("snap/chromium/common/chromium")),
                ],
                _ => vec![],
            }
        }

        #[cfg(target_os = "windows")]
        {
            let Some(local) = std::env::var_os("LOCALAPPDATA") else {
                return vec![];
            };
            let root = PathBuf::from(local);
            match browser {
                BrowserSource::Chrome => vec![
                    ("Chrome", root.join("Google/Chrome/User Data")),
                    ("Chrome Beta", root.join("Google/Chrome Beta/User Data")),
                    ("Chrome SxS", root.join("Google/Chrome SxS/User Data")),
                ],
                BrowserSource::Edge => vec![
                    ("Edge", root.join("Microsoft/Edge/User Data")),
                    ("Edge Beta", root.join("Microsoft/Edge Beta/User Data")),
                ],
                BrowserSource::Brave => vec![(
                    "Brave",
                    root.join("BraveSoftware/Brave-Browser/User Data"),
                )],
                BrowserSource::Chromium => vec![("Chromium", root.join("Chromium/User Data"))],
                _ => vec![],
            }
        }
    }
}

/// 依據作業系統慣例掃描本機已安裝的主流瀏覽器與設定檔數量。
///
/// 用途說明：讓設定頁的瀏覽器下拉選單只強調已安裝的瀏覽器，並於未安裝時協助排錯。
///
/// 設計思路：
/// 1. 複用 `probe_browser_profiles` 的實際探勘邏輯，確保顯示的 Profile 數與可同步清單完全一致。
/// 2. 在 macOS 下若因權限不足無法讀取目錄但資料夾存在，仍標記為已偵測。
/// 3. 在行動裝置平台上固定回傳空偵測清單以避免不必要 I/O。
///
/// 使用方式：直接呼叫即可，無須輸入參數，回傳固定順序的 `Vec<DetectedBrowserInfo>`。
pub fn detect_installed_browsers() -> Vec<DetectedBrowserInfo> {
    let sources = [
        BrowserSource::Chrome,
        BrowserSource::Edge,
        BrowserSource::Firefox,
        BrowserSource::Brave,
        BrowserSource::Safari,
        BrowserSource::Chromium,
    ];

    sources
        .into_iter()
        .map(|source| {
            let (detected, profile_count) = inspect_browser_installation(source);
            DetectedBrowserInfo {
                source,
                detected,
                profile_count,
            }
        })
        .collect()
}

/// 檢查單一瀏覽器於目前作業系統是否已安裝與對應設定檔數量。
fn inspect_browser_installation(browser: BrowserSource) -> (bool, usize) {
    #[cfg(not(desktop))]
    {
        let _ = browser;
        return (false, 0);
    }

    #[cfg(desktop)]
    {
        if matches!(browser, BrowserSource::Safari) {
            #[cfg(target_os = "macos")]
            {
                let Some(home) = dirs::home_dir() else {
                    return (false, 0);
                };
                let p1 = home.join("Library/Cookies/Cookies.binarycookies");
                let p2 = home.join(
                    "Library/Containers/com.apple.Safari/Data/Library/Cookies/Cookies.binarycookies",
                );
                let app_exists = Path::new("/Applications/Safari.app").exists();
                let exists = app_exists || p1.exists() || p2.exists();
                return (exists, usize::from(exists));
            }
            #[cfg(not(target_os = "macos"))]
            {
                return (false, 0);
            }
        }

        match probe_browser_profiles(browser) {
            Ok(profiles) => (!profiles.is_empty(), profiles.len()),
            Err(BrowserProbeError::PermissionDenied { .. })
            | Err(BrowserProbeError::NoCookiesDb { .. }) => (true, 0),
            Err(BrowserProbeError::NotInstalled { .. }) => (false, 0),
        }
    }
}

/// 探勘指定瀏覽器所有包含有效 Cookie 資料庫的設定檔清單。
///
/// 用途說明：同時服務前端設定檔下拉選單與後端 `sync_browser_cookies` 同步流程。
///
/// 設計思路：
/// 1. Chromium 系列（Chrome / Edge / Brave / Chromium）讀取 `Local State` 與所有子資料夾。
/// 2. Firefox 掃描各平台慣例目錄下的 `cookies.sqlite`。
/// 3. Safari（macOS）回傳預設 `Cookies.binarycookies` 路徑。
///
/// 使用方式：傳入 `BrowserSource`，成功回傳依優先順序排列的 `Vec<BrowserProfileInfo>`。
pub fn probe_browser_profiles(
    browser: BrowserSource,
) -> Result<Vec<BrowserProfileInfo>, BrowserProbeError> {
    #[cfg(not(desktop))]
    {
        let _ = browser;
        return Err(BrowserProbeError::NotInstalled {
            scanned_dirs: vec![],
        });
    }

    #[cfg(desktop)]
    match browser {
        BrowserSource::Safari => probe_safari_profiles(),
        BrowserSource::Firefox => probe_firefox_profiles(),
        BrowserSource::Chrome
        | BrowserSource::Edge
        | BrowserSource::Brave
        | BrowserSource::Chromium => probe_chromium_profiles(browser),
    }
}

/// 探勘 macOS Safari 的預設 Cookie 資料庫位置。
#[cfg(desktop)]
fn probe_safari_profiles() -> Result<Vec<BrowserProfileInfo>, BrowserProbeError> {
    #[cfg(target_os = "macos")]
    {
        let Some(home) = dirs::home_dir() else {
            return Err(BrowserProbeError::NotInstalled {
                scanned_dirs: vec![],
            });
        };
        let candidates = [
            home.join("Library/Containers/com.apple.Safari/Data/Library/Cookies/Cookies.binarycookies"),
            home.join("Library/Cookies/Cookies.binarycookies"),
        ];
        for path in &candidates {
            match fs::File::open(path) {
                Ok(_) => {
                    return Ok(vec![BrowserProfileInfo {
                        id: "Default".into(),
                        display_name: "Safari".into(),
                        browser_channel: "Safari".into(),
                        profile_path: path
                            .parent()
                            .map(|p| p.to_string_lossy().into_owned())
                            .unwrap_or_default(),
                        cookies_db_path: path.to_string_lossy().into_owned(),
                        is_last_used: true,
                    }]);
                }
                Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                    return Err(BrowserProbeError::PermissionDenied {
                        path: path.to_string_lossy().into_owned(),
                    });
                }
                Err(_) => continue,
            }
        }
        Err(BrowserProbeError::NotInstalled {
            scanned_dirs: candidates
                .iter()
                .map(|p| p.to_string_lossy().into_owned())
                .collect(),
        })
    }
    #[cfg(not(target_os = "macos"))]
    {
        Err(BrowserProbeError::NotInstalled {
            scanned_dirs: vec![],
        })
    }
}

/// 探勘 Firefox 所有包含 `cookies.sqlite` 的設定檔目錄。
#[cfg(desktop)]
fn probe_firefox_profiles() -> Result<Vec<BrowserProfileInfo>, BrowserProbeError> {
    let Some(home) = dirs::home_dir() else {
        return Err(BrowserProbeError::NotInstalled {
            scanned_dirs: vec![],
        });
    };

    let mut candidates: Vec<PathBuf> = Vec::new();
    #[cfg(target_os = "macos")]
    {
        candidates.push(home.join("Library/Application Support/Firefox/Profiles"));
    }
    #[cfg(target_os = "linux")]
    {
        candidates.push(home.join(".mozilla/firefox"));
        candidates.push(home.join("snap/firefox/common/.mozilla/firefox"));
        candidates.push(home.join(".var/app/org.mozilla.firefox/.mozilla/firefox"));
    }
    #[cfg(target_os = "windows")]
    if let Some(roaming) = std::env::var_os("APPDATA") {
        candidates.push(PathBuf::from(roaming).join("Mozilla/Firefox/Profiles"));
    }

    let mut profiles: Vec<BrowserProfileInfo> = Vec::new();
    let mut existing_dirs: Vec<PathBuf> = Vec::new();

    for dir in &candidates {
        if !dir.exists() {
            continue;
        }
        existing_dirs.push(dir.clone());
        let entries = match fs::read_dir(dir) {
            Ok(iter) => iter,
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                return Err(BrowserProbeError::PermissionDenied {
                    path: dir.to_string_lossy().into_owned(),
                });
            }
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_dir() {
                continue;
            }
            let db_path = p.join("cookies.sqlite");
            match fs::File::open(&db_path) {
                Ok(_) => {
                    let id = entry.file_name().to_string_lossy().into_owned();
                    let is_default = id.to_lowercase().contains("default-release")
                        || id.to_lowercase().ends_with(".default");
                    profiles.push(BrowserProfileInfo {
                        display_name: id.clone(),
                        id,
                        browser_channel: "Firefox".into(),
                        profile_path: p.to_string_lossy().into_owned(),
                        cookies_db_path: db_path.to_string_lossy().into_owned(),
                        is_last_used: is_default,
                    });
                }
                Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                    return Err(BrowserProbeError::PermissionDenied {
                        path: db_path.to_string_lossy().into_owned(),
                    });
                }
                Err(_) => continue,
            }
        }
    }

    if !profiles.is_empty() {
        profiles.sort_by(|a, b| b.is_last_used.cmp(&a.is_last_used).then_with(|| a.id.cmp(&b.id)));
        return Ok(profiles);
    }
    if let Some(first_dir) = existing_dirs.first() {
        return Err(BrowserProbeError::NoCookiesDb {
            browser_dir: first_dir.to_string_lossy().into_owned(),
        });
    }
    Err(BrowserProbeError::NotInstalled {
        scanned_dirs: candidates
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect(),
    })
}

/// 探勘所有 Chromium 系候選資料夾（包含 Beta / Canary / Dev）中的合法 Cookie 設定檔。
#[cfg(desktop)]
fn probe_chromium_profiles(
    browser: BrowserSource,
) -> Result<Vec<BrowserProfileInfo>, BrowserProbeError> {
    let candidates = candidate_browser_user_data_dirs(browser);
    let mut all_profiles: Vec<BrowserProfileInfo> = Vec::new();
    let mut first_existing_dir: Option<String> = None;

    for (channel, base_dir) in &candidates {
        if !base_dir.exists() {
            continue;
        }
        if first_existing_dir.is_none() {
            first_existing_dir = Some(base_dir.to_string_lossy().into_owned());
        }
        match parse_local_state_profiles(base_dir, channel) {
            Ok(mut found) => all_profiles.append(&mut found),
            Err(BrowserProbeError::PermissionDenied { path }) => {
                return Err(BrowserProbeError::PermissionDenied { path });
            }
            Err(_) => {}
        }
    }

    if !all_profiles.is_empty() {
        all_profiles.sort_by(|a, b| {
            b.is_last_used
                .cmp(&a.is_last_used)
                .then_with(|| (a.id != "Default").cmp(&(b.id != "Default")))
                .then_with(|| a.browser_channel.cmp(&b.browser_channel))
                .then_with(|| a.id.cmp(&b.id))
        });
        return Ok(all_profiles);
    }

    if let Some(dir) = first_existing_dir {
        return Err(BrowserProbeError::NoCookiesDb { browser_dir: dir });
    }
    Err(BrowserProbeError::NotInstalled {
        scanned_dirs: candidates
            .into_iter()
            .map(|(_, p)| p.to_string_lossy().into_owned())
            .collect(),
    })
}

/// 解析單一 Chromium `User Data` 目錄的 `Local State` 與所有含 `Cookies` 的設定檔子資料夾。
///
/// 用途說明：準確辨識 `Default`、`Profile *` 與自訂名稱設定檔，並取得使用者顯示名稱與 `last_used` 標記。
///
/// 設計思路：
/// 1. 若讀取 `Local State`、`read_dir` 或實際開啟 `Cookies` 時發生 `PermissionDenied`，立即向上回報 TCC 權限錯誤。
/// 2. 優先採用 `<profile>/Network/Cookies`，其次才使用 `<profile>/Cookies`，明確忽略 `Safe Browsing Cookies`。
///
/// 使用方式：傳入 Chromium `User Data` 路徑與頻道名稱，回傳排序後之 `Vec<BrowserProfileInfo>`。
pub fn parse_local_state_profiles(
    base_dir: &Path,
    channel: &str,
) -> Result<Vec<BrowserProfileInfo>, BrowserProbeError> {
    // 步驟 1：嘗試讀取 Local State JSON 以取得 last_used 與顯示名稱對照表
    let mut last_used: Option<String> = None;
    let mut display_names: BTreeMap<String, String> = BTreeMap::new();
    let local_state_path = base_dir.join("Local State");
    if local_state_path.exists() {
        match fs::read_to_string(&local_state_path) {
            Ok(raw) => {
                if let Ok(json) = serde_json::from_str::<serde_json::Value>(&raw) {
                    last_used = json
                        .pointer("/profile/last_used")
                        .and_then(|v| v.as_str())
                        .map(str::to_string);
                    if let Some(info_cache) =
                        json.pointer("/profile/info_cache").and_then(|v| v.as_object())
                    {
                        for (folder, meta) in info_cache {
                            let label = meta
                                .get("name")
                                .and_then(|v| v.as_str())
                                .filter(|s| !s.trim().is_empty())
                                .unwrap_or(folder);
                            display_names.insert(folder.clone(), label.to_string());
                        }
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                return Err(BrowserProbeError::PermissionDenied {
                    path: local_state_path.to_string_lossy().into_owned(),
                });
            }
            Err(_) => {}
        }
    }

    // 步驟 2：彙整所有候選設定檔資料夾（聯集 Default、Profile * 與 info_cache 鍵名）
    let mut candidate_folders: BTreeSet<String> = BTreeSet::new();
    for key in display_names.keys() {
        candidate_folders.insert(key.clone());
    }
    let entries = match fs::read_dir(base_dir) {
        Ok(iter) => iter,
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            return Err(BrowserProbeError::PermissionDenied {
                path: base_dir.to_string_lossy().into_owned(),
            });
        }
        Err(_) => {
            return Err(BrowserProbeError::NoCookiesDb {
                browser_dir: base_dir.to_string_lossy().into_owned(),
            });
        }
    };
    for entry in entries.flatten() {
        if !entry.path().is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == "Default" || name.starts_with("Profile ") {
            candidate_folders.insert(name);
        }
    }

    // 步驟 3：逐一檢查真正的 Cookies 資料庫檔案（排除 Safe Browsing Cookies）並驗證讀取權限
    let mut profiles: Vec<BrowserProfileInfo> = Vec::new();
    for folder in candidate_folders {
        let profile_dir = base_dir.join(&folder);
        if !profile_dir.is_dir() {
            continue;
        }
        let db_candidates = [
            profile_dir.join("Network").join("Cookies"),
            profile_dir.join("Cookies"),
        ];
        for db_path in db_candidates {
            if !db_path.exists() || !db_path.is_file() {
                continue;
            }
            let file_name = db_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("");
            if !file_name.eq_ignore_ascii_case("Cookies") {
                continue;
            }
            match fs::File::open(&db_path) {
                Ok(_) => {
                    let display_name = display_names
                        .get(&folder)
                        .cloned()
                        .unwrap_or_else(|| folder.clone());
                    let is_last = last_used.as_deref() == Some(folder.as_str());
                    profiles.push(BrowserProfileInfo {
                        id: folder.clone(),
                        display_name,
                        browser_channel: channel.to_string(),
                        profile_path: profile_dir.to_string_lossy().into_owned(),
                        cookies_db_path: db_path.to_string_lossy().into_owned(),
                        is_last_used: is_last,
                    });
                    break;
                }
                Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                    return Err(BrowserProbeError::PermissionDenied {
                        path: db_path.to_string_lossy().into_owned(),
                    });
                }
                Err(_) => continue,
            }
        }
    }

    profiles.sort_by(|a, b| {
        b.is_last_used
            .cmp(&a.is_last_used)
            .then_with(|| (a.id != "Default").cmp(&(b.id != "Default")))
            .then_with(|| a.id.cmp(&b.id))
    });

    if profiles.is_empty() {
        return Err(BrowserProbeError::NoCookiesDb {
            browser_dir: base_dir.to_string_lossy().into_owned(),
        });
    }
    Ok(profiles)
}

/// 將瀏覽器 Cookie SQLite 資料庫安全快照至暫存目錄（扁平化為 `<stage_dir>/Cookies`）。
///
/// 用途說明：避開 Chrome 執行時的 WAL 鎖檔衝突，並統一檔名結構以防止 `yt-dlp` 誤讀 `Safe Browsing Cookies`。
///
/// 設計思路：
/// 1. 先驗證來源檔讀取權限，若遭 macOS TCC 拒絕直接回傳含 `PermissionDenied` 前綴之明確錯誤。
/// 2. 優先使用 `rusqlite::backup::Backup` 產生一致性單檔快照（無需關閉 Chrome）。
/// 3. 若來源受嚴格獨占鎖阻擋，退回直接複製主檔與 `-wal` / `-shm` 副檔至暫存目錄。
///
/// 使用方式：傳入來源 `Cookies`（或 `cookies.sqlite`）路徑與目標暫存資料夾，回傳快照檔路徑。
pub fn stage_cookies_database(
    cookies_db_path: &Path,
    stage_dir: &Path,
) -> Result<PathBuf, String> {
    if let Err(e) = fs::File::open(cookies_db_path) {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            return Err(format!(
                "PermissionDenied: Operation not permitted reading {}",
                cookies_db_path.display()
            ));
        }
        return Err(format!(
            "Failed to open cookies database {}: {e}",
            cookies_db_path.display()
        ));
    }

    let _ = fs::remove_dir_all(stage_dir);
    fs::create_dir_all(stage_dir).map_err(|e| e.to_string())?;

    let target_name = cookies_db_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Cookies");
    let staged_path = stage_dir.join(target_name);

    // 步驟 1：優先以 SQLite Online Backup API 取得一致性無鎖快照
    let backup_result = (|| -> Result<(), rusqlite::Error> {
        let src = rusqlite::Connection::open_with_flags(
            cookies_db_path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        src.busy_timeout(std::time::Duration::from_millis(1500))?;
        let mut dst = rusqlite::Connection::open(&staged_path)?;
        let backup = rusqlite::backup::Backup::new(&src, &mut dst)?;
        backup.run_to_completion(100, std::time::Duration::from_millis(10), None)?;
        Ok(())
    })();

    if backup_result.is_ok() && staged_path.exists() {
        return Ok(staged_path);
    }

    // 步驟 2：備援方案——直接複製主資料庫與 WAL/SHM 附屬檔
    let _ = fs::remove_file(&staged_path);
    fs::copy(cookies_db_path, &staged_path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            format!(
                "PermissionDenied: Operation not permitted copying {}",
                cookies_db_path.display()
            )
        } else {
            format!("Failed to copy cookies database: {e}")
        }
    })?;
    for suffix in ["-wal", "-shm"] {
        let sidecar = PathBuf::from(format!("{}{suffix}", cookies_db_path.to_string_lossy()));
        if sidecar.exists() {
            let dst_sidecar = PathBuf::from(format!("{}{suffix}", staged_path.to_string_lossy()));
            let _ = fs::copy(&sidecar, &dst_sidecar);
        }
    }
    Ok(staged_path)
}

/// 將 Chromium 資料庫使用的 Windows epoch 微秒時間戳轉換為 Netscape Cookie Unix 秒數。
///
/// 用途說明：macOS 原生 Chrome 解密備援輸出 Netscape `cookies.txt` 時需要標準 Unix 秒數到期時間。
///
/// 設計思路：Chromium epoch 起始於 1601-01-01（距 1970-01-01 相差 11,644,473,600 秒）；
/// Session cookie（值 `<= 0`）依規格輸出 `0`。
///
/// 使用方式：傳入 `expires_utc`（微秒），回傳 Unix 秒數。
#[cfg(any(target_os = "macos", test))]
fn chromium_epoch_to_unix_secs(expires_utc_micros: i64) -> i64 {
    const WINDOWS_TO_UNIX_EPOCH_SECS: i64 = 11_644_473_600;
    if expires_utc_micros <= 0 {
        return 0;
    }
    let secs = (expires_utc_micros / 1_000_000) - WINDOWS_TO_UNIX_EPOCH_SECS;
    secs.max(0)
}

/// 格式化單筆 Netscape HTTP Cookie 文字行（支援 `#HttpOnly_` 前綴）。
///
/// 用途說明：統一標準化原生解密與貼上轉換的輸出格式，確保 `yt-dlp` 與 `analyze_netscape_cookies` 皆可正確讀取。
fn format_netscape_cookie_line(
    domain: &str,
    path: &str,
    secure: bool,
    http_only: bool,
    expires_unix: i64,
    name: &str,
    value: &str,
) -> String {
    let prefix = if http_only { "#HttpOnly_" } else { "" };
    let include_subdomains = if domain.starts_with('.') {
        "TRUE"
    } else {
        "FALSE"
    };
    let secure_flag = if secure { "TRUE" } else { "FALSE" };
    let safe_value = value.replace(['\r', '\n', '\t'], "");
    format!(
        "{prefix}{domain}\t{include_subdomains}\t{path}\t{secure_flag}\t{expires_unix}\t{name}\t{safe_value}\n"
    )
}

/// 依 macOS Chrome / Chromium 瀏覽器頻道回傳可能的 Keychain `service` 與 `account` 查詢組合。
#[cfg(target_os = "macos")]
fn macos_keychain_candidates(browser: BrowserSource, channel: &str) -> Vec<(&'static str, &'static str)> {
    match browser {
        BrowserSource::Chrome => {
            if channel.contains("Canary") {
                vec![
                    ("Chrome Canary Safe Storage", "Chrome Canary"),
                    ("Chrome Safe Storage", "Chrome"),
                ]
            } else if channel.contains("Beta") {
                vec![
                    ("Chrome Beta Safe Storage", "Chrome Beta"),
                    ("Chrome Safe Storage", "Chrome"),
                ]
            } else if channel.contains("Dev") {
                vec![
                    ("Chrome Dev Safe Storage", "Chrome Dev"),
                    ("Chrome Safe Storage", "Chrome"),
                ]
            } else {
                vec![("Chrome Safe Storage", "Chrome")]
            }
        }
        BrowserSource::Edge => vec![("Microsoft Edge Safe Storage", "Microsoft Edge")],
        BrowserSource::Brave => vec![("Brave Safe Storage", "Brave")],
        BrowserSource::Chromium => vec![("Chromium Safe Storage", "Chromium")],
        _ => vec![],
    }
}

/// 透過 macOS 系統內建 `/usr/bin/security` 指令讀取瀏覽器 Safe Storage 金鑰密碼。
#[cfg(target_os = "macos")]
fn read_macos_keychain_password(browser: BrowserSource, channel: &str) -> Result<String, String> {
    let mut last_err = String::new();
    for (service, account) in macos_keychain_candidates(browser, channel) {
        let out = std::process::Command::new("/usr/bin/security")
            .args(["find-generic-password", "-w", "-a", account, "-s", service])
            .output()
            .map_err(|e| format!("keychain security command failed: {e}"))?;
        if out.status.success() {
            let pw = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !pw.is_empty() {
                return Ok(pw);
            }
        } else {
            last_err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        }

        // 部分新版 Chrome 或自訂項目可能不含 -a account，補做僅以 -s service 查詢
        let fallback = std::process::Command::new("/usr/bin/security")
            .args(["find-generic-password", "-w", "-s", service])
            .output()
            .map_err(|e| format!("keychain security fallback failed: {e}"))?;
        if fallback.status.success() {
            let pw = String::from_utf8_lossy(&fallback.stdout).trim().to_string();
            if !pw.is_empty() {
                return Ok(pw);
            }
        } else if last_err.is_empty() {
            last_err = String::from_utf8_lossy(&fallback.stderr).trim().to_string();
        }
    }
    Err(format!(
        "keychain access denied or missing Safe Storage password ({last_err})"
    ))
}

/// 於 macOS 上使用純 Rust PBKDF2-SHA1 + AES-128-CBC 直接解密 Chromium SQLite Cookie 快照檔。
///
/// 用途說明：當 `yt-dlp --cookies-from-browser` 子程序受環境或路徑問題阻擋時作為原生備援。
///
/// 設計思路：
/// 1. 讀取 macOS Keychain 的 Safe Storage 密碼並透過 PBKDF2-HMAC-SHA1（1003 次、salt `saltysalt`）衍生 16-byte 金鑰。
/// 2. 讀取快照資料庫的 `meta.version` 與 `cookies` 資料表，針對 `v10`/`v11` 前綴執行 AES-128-CBC 解密。
/// 3. 針對 Chromium DB version >= 24 自動剝除前 32-byte `SHA-256(host_key)` 驗證前綴，並輸出標準 Netscape Cookie 檔。
///
/// 使用方式：傳入瀏覽器類型、頻道名稱、快照 DB 路徑與目標輸出路徑，回傳成功寫入之有效 Cookie 筆數。
#[cfg(target_os = "macos")]
pub fn export_macos_chromium_cookies_native(
    browser: BrowserSource,
    channel: &str,
    staged_db_path: &Path,
    export_path: &Path,
) -> Result<usize, String> {
    use aes::cipher::{block_padding::Pkcs7, BlockDecryptMut, KeyIvInit};
    use hmac::Hmac;
    use sha1::Sha1;
    use sha2::{Digest, Sha256};

    type Aes128CbcDec = cbc::Decryptor<aes::Aes128>;

    // 步驟 1：自 macOS 鑰匙圈取得密碼並衍生 AES-128 金鑰
    let password = read_macos_keychain_password(browser, channel)?;
    let mut key = [0u8; 16];
    pbkdf2::pbkdf2::<Hmac<Sha1>>(password.as_bytes(), b"saltysalt", 1003, &mut key)
        .map_err(|e| format!("failed to derive keychain key: {e}"))?;
    let iv = [b' '; 16];

    // 步驟 2：唯讀開啟已快照之 SQLite 資料庫並讀取 schema version
    let conn = rusqlite::Connection::open_with_flags(
        staged_db_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .map_err(|e| format!("failed to open staged cookies DB: {e}"))?;

    let db_version: i64 = conn
        .query_row(
            "SELECT value FROM meta WHERE key = 'version'",
            [],
            |row| {
                let raw: rusqlite::types::Value = row.get(0)?;
                Ok(match raw {
                    rusqlite::types::Value::Integer(n) => n,
                    rusqlite::types::Value::Text(s) => s.trim().parse::<i64>().unwrap_or(0),
                    _ => 0,
                })
            },
        )
        .unwrap_or(0);

    // 步驟 3：逐列解密並組成標準 Netscape HTTP Cookie 格式文字
    let mut stmt = conn
        .prepare(
            "SELECT host_key, name, value, encrypted_value, path, expires_utc, is_secure, is_httponly FROM cookies",
        )
        .map_err(|e| format!("failed to query cookies table: {e}"))?;

    let rows = stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Vec<u8>>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, i64>(5)?,
                row.get::<_, i64>(6)? != 0,
                row.get::<_, i64>(7)? != 0,
            ))
        })
        .map_err(|e| format!("failed to iterate cookies rows: {e}"))?;

    let mut out = String::from("# Netscape HTTP Cookie File\n");
    let mut count = 0usize;

    for row in rows.flatten() {
        let (host_key, name, plain_value, encrypted_value, path, expires_utc, is_secure, is_httponly) =
            row;
        if host_key.trim().is_empty() || name.trim().is_empty() {
            continue;
        }

        let resolved_value = if !plain_value.is_empty() {
            plain_value
        } else if encrypted_value.len() > 3
            && (&encrypted_value[..3] == b"v10" || &encrypted_value[..3] == b"v11")
        {
            let mut buf = encrypted_value[3..].to_vec();
            let Ok(decrypted) = Aes128CbcDec::new(&key.into(), &iv.into())
                .decrypt_padded_mut::<Pkcs7>(&mut buf)
            else {
                continue;
            };
            // Chromium DB v24 起於解密明文最前方附加 32-byte SHA-256(host_key) 雜湊前綴
            let value_bytes = if db_version >= 24 && decrypted.len() >= 32 {
                let expected = Sha256::digest(host_key.as_bytes());
                if &decrypted[..32] == expected.as_slice() {
                    &decrypted[32..]
                } else {
                    decrypted
                }
            } else {
                decrypted
            };
            let Ok(s) = std::str::from_utf8(value_bytes) else {
                continue;
            };
            s.to_string()
        } else {
            continue;
        };

        let expires_unix = chromium_epoch_to_unix_secs(expires_utc);
        out.push_str(&format_netscape_cookie_line(
            &host_key,
            &path,
            is_secure,
            is_httponly,
            expires_unix,
            &name,
            &resolved_value,
        ));
        count += 1;
    }

    if count == 0 {
        return Err("failed to decrypt any cookies from macOS Chrome database".into());
    }

    if let Some(parent) = export_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(export_path, out).map_err(|e| e.to_string())?;
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(export_path, fs::Permissions::from_mode(0o600));
    }
    Ok(count)
}

/// 取得使用者透過「貼上文字匯入」保存的標準 Netscape Cookie 檔案路徑。
///
/// 用途說明：集中管理由行動版或桌面版直接貼上並正規化後的 Cookie 檔案，避開 Android Scoped Storage `content://` 限制。
///
/// 設計思路：置於 App 專屬資料目錄的 `auth/imported_cookies.txt`，與瀏覽器同步快取檔隔離。
///
/// 使用方式：傳入 `app_data_dir`，回傳完整 `PathBuf`。
pub fn imported_cookies_path(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join("auth").join("imported_cookies.txt")
}

/// 正規化並驗證 Cookie 匯入時的目標網域。
fn normalize_cookie_domain(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().to_ascii_lowercase();
    let without_scheme = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .unwrap_or(&trimmed);
    let host_part = without_scheme.split('/').next().unwrap_or("");
    let host_no_port = host_part.split(':').next().unwrap_or("");
    let normalized = host_no_port.trim_start_matches('.').trim();
    if normalized.is_empty()
        || !normalized.contains('.')
        || !normalized
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
    {
        return Err("請選擇或輸入有效的目標網站網域（例如 threads.com）。".into());
    }
    Ok(normalized.to_string())
}

/// 依目標網域擴展原始 `Cookie:` Header 應同步寫入的網域清單（Threads 與 X 自動補齊雙網域）。
fn domain_targets_for_raw_header(domain: &str) -> Vec<String> {
    if domain == "threads.com"
        || domain.ends_with(".threads.com")
        || domain == "threads.net"
        || domain.ends_with(".threads.net")
    {
        return vec![".threads.com".into(), ".threads.net".into()];
    }
    if domain == "x.com"
        || domain.ends_with(".x.com")
        || domain == "twitter.com"
        || domain.ends_with(".twitter.com")
    {
        return vec![".x.com".into(), ".twitter.com".into()];
    }
    vec![format!(".{domain}")]
}

/// 將原始 HTTP `Cookie:` Header 字串轉換為標準 Netscape HTTP Cookie File 內容。
fn convert_raw_cookie_header_to_netscape(raw: &str, domain: &str) -> Result<String, String> {
    let targets = domain_targets_for_raw_header(domain);
    let mut out = String::from("# Netscape HTTP Cookie File\n");
    let mut count = 0usize;

    for chunk in raw.split([';', '\n', '\r']) {
        let mut piece = chunk.trim();
        if piece.is_empty() || piece.starts_with('#') {
            continue;
        }
        // 允許使用者整行貼上包含 "Cookie:" 前綴的請求標頭
        if let Some(rest) = piece
            .strip_prefix("cookie:")
            .or_else(|| piece.strip_prefix("Cookie:"))
            .or_else(|| piece.strip_prefix("COOKIE:"))
        {
            piece = rest.trim();
        }
        let Some((k, v)) = piece.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        if key.is_empty() || key.chars().any(char::is_whitespace) {
            continue;
        }
        for target_domain in &targets {
            out.push_str(&format_netscape_cookie_line(
                target_domain,
                "/",
                true,
                false,
                0,
                key,
                val,
            ));
        }
        count += 1;
    }

    if count == 0 {
        return Err("無法從貼上的內容解析出有效的 Cookie，請確認為 Netscape cookies.txt 或 name=value; 格式。".into());
    }
    Ok(out)
}

/// 擷取單列 Netscape Cookie 的去重鍵值 `(domain, path, name)`；若為註解或無效列則回傳 `None`。
fn netscape_cookie_dedup_key(line: &str) -> Option<(String, String, String)> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    let clean = if let Some(rest) = trimmed.strip_prefix("#HttpOnly_") {
        rest
    } else if trimmed.starts_with('#') {
        return None;
    } else {
        trimmed
    };
    let parts: Vec<&str> = clean.split('\t').collect();
    if parts.len() < 7 {
        return None;
    }
    let domain = parts[0].trim().to_ascii_lowercase();
    let path = parts[2].trim().to_string();
    let name = parts[5].trim().to_string();
    if domain.is_empty() || name.is_empty() {
        return None;
    }
    Some((domain, path, name))
}

/// 合併既有與新匯入的 Netscape Cookie 文字（依 `domain + path + name` 去重並以新值覆蓋同名項目）。
///
/// 用途說明：使用者依序貼上 A 網站與 B 網站的 Cookie 時，保留兩者而不互相覆蓋清空。
/// 設計思路：以 `Vec<(key, line)>` 與 `HashMap<key, idx>` 維持原本順序並達成 O(1) 同鍵更新。
fn merge_netscape_cookies(existing: &str, incoming: &str) -> String {
    let mut entries: Vec<String> = Vec::new();
    let mut index_by_key: HashMap<(String, String, String), usize> = HashMap::new();

    for src in [existing, incoming] {
        for raw_line in src.lines() {
            let trimmed = raw_line.trim();
            let Some(key) = netscape_cookie_dedup_key(trimmed) else {
                continue;
            };
            if let Some(&idx) = index_by_key.get(&key) {
                entries[idx] = trimmed.to_string();
            } else {
                index_by_key.insert(key, entries.len());
                entries.push(trimmed.to_string());
            }
        }
    }

    let mut out = String::from("# Netscape HTTP Cookie File\n");
    for line in entries {
        out.push_str(&line);
        out.push('\n');
    }
    out
}

/// 解析使用者貼上的 Cookie 文字（自動辨識 Netscape `cookies.txt` 或原始 `Cookie:` Header）並合併寫入專屬檔案。
///
/// 用途說明：提供 Android（受沙盒限制無法直讀瀏覽器 SQLite）及桌面使用者最穩定的多站 Cookie 匯入方式。
///
/// 設計思路：
/// 1. 優先透過 `analyze_netscape_cookies` 偵測是否為標準 Netscape 格式；若有效筆數 > 0 則保留原紀錄並補齊標頭。
/// 2. 否則以原始 `Cookie:` Header 解析，依 `default_domain` 轉換為標準 Netscape 列（Threads 自動補寫 `.threads.com` 與 `.threads.net`）。
/// 3. 讀取既有 `<app_data_dir>/auth/imported_cookies.txt` 並以 `merge_netscape_cookies` 依 `(domain, path, name)` 合併，避免後貼的網站清掉先貼的網站。
/// 4. 寫入後設定 Unix 權限 `0600`，避免明文憑證遭其他程式讀取。
///
/// 使用方式：傳入貼上文字、預設目標網域與 `app_data_dir`，成功時回傳 `(檔案路徑, 各平台統計)`。
pub fn normalize_and_import_cookies_text(
    raw_text: &str,
    default_domain: &str,
    app_data_dir: &Path,
) -> Result<(String, CookieDomainStats), String> {
    let trimmed = raw_text.trim();
    if trimmed.is_empty() {
        return Err("請先貼上 cookies.txt 內容或 Cookie: Header 字串。".into());
    }

    // 步驟 1：自動判斷輸入格式是否已為 Netscape cookies.txt
    let normalized = if analyze_netscape_cookies(trimmed).total > 0 {
        if trimmed.starts_with("# Netscape HTTP Cookie File") {
            format!("{trimmed}\n")
        } else {
            format!("# Netscape HTTP Cookie File\n{trimmed}\n")
        }
    } else {
        // 步驟 2：非 Netscape 格式時，嘗試以原始 Cookie Header 轉檔
        let domain = normalize_cookie_domain(default_domain)?;
        convert_raw_cookie_header_to_netscape(trimmed, &domain)?
    };

    if analyze_netscape_cookies(&normalized).total == 0 {
        return Err("未解析出任何有效的 Cookie 紀錄。".into());
    }

    // 步驟 3：合併既有 imported_cookies.txt 後寫回受保護的 App 專屬認證檔案
    let out_path = imported_cookies_path(app_data_dir);
    let existing = fs::read_to_string(&out_path).unwrap_or_default();
    let merged = merge_netscape_cookies(&existing, &normalized);
    let stats = analyze_netscape_cookies(&merged);

    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(&out_path, merged).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&out_path, fs::Permissions::from_mode(0o600));
    }

    Ok((out_path.to_string_lossy().into_owned(), stats))
}

/// 組合自動掃描 `cookies.txt` 時要檢查的候選下載目錄清單。
fn candidate_download_cookie_dirs(preferred_download_dir: &str) -> Vec<PathBuf> {
    let mut search_dirs: Vec<PathBuf> = Vec::new();
    let mut push_unique = |dir: PathBuf| {
        if !search_dirs.contains(&dir) {
            search_dirs.push(dir);
        }
    };

    if let Some(sys_dl) = dirs::download_dir() {
        push_unique(sys_dl);
    }
    // Android 上 dirs::download_dir() 常回傳 None，因此顯式納入系統公開下載資料夾
    #[cfg(target_os = "android")]
    {
        push_unique(PathBuf::from("/storage/emulated/0/Download"));
        push_unique(PathBuf::from("/storage/emulated/0/Download/OmniFetch"));
    }
    if !preferred_download_dir.trim().is_empty() {
        push_unique(PathBuf::from(preferred_download_dir.trim()));
    }
    search_dirs
}

/// 自動掃描系統下載資料夾或程式下載目錄中最新匯出的 `cookies.txt` 檔案。
///
/// 用途說明：協助瀏覽器無法直接解密鑰匙圈或位於 Android 沙盒的使用者，一鍵套用透過擴充套件匯出的 Netscape Cookie 檔。
///
/// 設計思路：
/// 1. 優先檢查標準檔名 `cookies.txt`，其次掃描含 `cookies` 且副檔名為 `.txt` 的最新檔案。
/// 2. 讀取內容並透過 `analyze_netscape_cookies` 驗證至少包含 1 筆有效 Cookie，避免誤選其他文字檔。
///
/// 使用方式：傳入使用者的下載目錄路徑（可為空），找到合法檔案時回傳完整路徑字串。
pub fn scan_downloads_cookies_txt(preferred_download_dir: &str) -> Option<String> {
    let search_dirs = candidate_download_cookie_dirs(preferred_download_dir);

    let mut candidates: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    for dir in search_dirs {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let lower = file_name.to_lowercase();
            if lower.ends_with(".txt") && lower.contains("cookie") {
                let mtime = entry
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(std::time::UNIX_EPOCH);
                candidates.push((mtime, path));
            }
        }
    }

    // 步驟 2：優先將確切名為 `cookies.txt` 且較新的檔案排到最前面檢查
    candidates.sort_by(|a, b| {
        let a_exact = a
            .1
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case("cookies.txt"));
        let b_exact = b
            .1
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case("cookies.txt"));
        b_exact.cmp(&a_exact).then_with(|| b.0.cmp(&a.0))
    });

    for (_mtime, path) in candidates {
        if let Ok(content) = fs::read_to_string(&path) {
            if analyze_netscape_cookies(&content).total > 0 {
                return Some(path.to_string_lossy().into_owned());
            }
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_netscape_cookies_with_httponly() {
        let sample = "# Netscape HTTP Cookie File\n\
            .youtube.com\tTRUE\t/\tTRUE\t0\tVISITOR\tabc\n\
            #HttpOnly_.threads.com\tTRUE\t/\tTRUE\t0\tsessionid\tsec123\n\
            .threads.net\tTRUE\t/\tTRUE\t0\tcsrftoken\ttok456\n";
        let header = parse_netscape_cookies(sample, &["threads.com", "threads.net"]).unwrap();
        assert!(header.contains("sessionid=sec123"));
        assert!(header.contains("csrftoken=tok456"));
        assert!(!header.contains("VISITOR"));
    }

    #[test]
    fn analyzes_per_domain_cookie_stats() {
        let sample = "# Netscape HTTP Cookie File\n\
            #HttpOnly_.threads.com\tTRUE\t/\tTRUE\t0\tsessionid\tsec123\n\
            .threads.net\tTRUE\t/\tTRUE\t0\tcsrftoken\ttok456\n\
            .instagram.com\tTRUE\t/\tTRUE\t0\tds_user_id\t12345\n\
            .youtube.com\tTRUE\t/\tTRUE\t0\tSID\txyz\n\
            .x.com\tTRUE\t/\tTRUE\t0\tauth_token\txxx\n\
            .bilibili.com\tTRUE\t/\tTRUE\t0\tSESSDATA\tbbb\n";
        let stats = analyze_netscape_cookies(sample);
        assert_eq!(stats.total, 6);
        assert_eq!(stats.threads, 2);
        assert_eq!(stats.instagram, 1);
        assert_eq!(stats.youtube, 1);
        assert_eq!(stats.x_twitter, 1);
        assert_eq!(stats.bilibili, 1);
    }

    #[test]
    fn detects_cookies_txt_in_download_dir() {
        let dir =
            std::env::temp_dir().join(format!("omnifetch_cookies_scan_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("cookies.txt");
        fs::write(
            &file,
            "# Netscape HTTP Cookie File\n.threads.com\tTRUE\t/\tTRUE\t0\tsessionid\tok\n",
        )
        .unwrap();

        let found = scan_downloads_cookies_txt(&dir.to_string_lossy());
        assert_eq!(found, Some(file.to_string_lossy().into_owned()));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_local_state_profiles_and_prefers_last_used() {
        let root =
            std::env::temp_dir().join(format!("omnifetch_chrome_probe_{}", uuid::Uuid::new_v4()));
        let def_dir = root.join("Default");
        let work_dir = root.join("Profile 2");
        let custom_dir = root.join("MyCustomProfile");
        fs::create_dir_all(def_dir.join("Network")).unwrap();
        fs::create_dir_all(&work_dir).unwrap();
        fs::create_dir_all(&custom_dir).unwrap();

        fs::write(def_dir.join("Network").join("Cookies"), b"sqlite-def").unwrap();
        fs::write(def_dir.join("Safe Browsing Cookies"), b"ignore-me").unwrap();
        fs::write(work_dir.join("Cookies"), b"sqlite-work").unwrap();
        fs::write(custom_dir.join("Cookies"), b"sqlite-custom").unwrap();

        let local_state = serde_json::json!({
            "profile": {
                "last_used": "Profile 2",
                "info_cache": {
                    "Default": { "name": "個人帳號" },
                    "Profile 2": { "name": "工作帳號" },
                    "MyCustomProfile": { "name": "自訂設定檔" }
                }
            }
        });
        fs::write(
            root.join("Local State"),
            serde_json::to_string(&local_state).unwrap(),
        )
        .unwrap();

        let profiles = parse_local_state_profiles(&root, "Chrome").unwrap();
        assert_eq!(profiles.len(), 3);
        assert_eq!(profiles[0].id, "Profile 2");
        assert_eq!(profiles[0].display_name, "工作帳號");
        assert!(profiles[0].is_last_used);
        assert_eq!(profiles[1].id, "Default");
        assert!(profiles[1].cookies_db_path.ends_with("Network/Cookies"));
        assert_eq!(profiles[2].id, "MyCustomProfile");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn stages_locked_sqlite_cookies_db_cleanly() {
        let root =
            std::env::temp_dir().join(format!("omnifetch_stage_db_{}", uuid::Uuid::new_v4()));
        let src_dir = root.join("src");
        let stage_dir = root.join("stage");
        fs::create_dir_all(&src_dir).unwrap();
        let src_db = src_dir.join("Cookies");

        // 建立 WAL 模式之模擬 Chrome Cookies SQLite 並保持開啟狀態模擬執行中鎖定
        let src_conn = rusqlite::Connection::open(&src_db).unwrap();
        src_conn
            .execute_batch(
                "PRAGMA journal_mode=WAL;
                 CREATE TABLE cookies (host_key TEXT, name TEXT, value TEXT);
                 INSERT INTO cookies VALUES ('.threads.com', 'sessionid', 'abc123');",
            )
            .unwrap();

        let staged = stage_cookies_database(&src_db, &stage_dir).unwrap();
        assert!(staged.exists());
        assert_eq!(staged.file_name().and_then(|n| n.to_str()), Some("Cookies"));

        let verify_conn = rusqlite::Connection::open(&staged).unwrap();
        let val: String = verify_conn
            .query_row(
                "SELECT value FROM cookies WHERE name = 'sessionid'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(val, "abc123");

        drop(verify_conn);
        drop(src_conn);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn converts_chromium_epoch_and_formats_netscape_line() {
        assert_eq!(chromium_epoch_to_unix_secs(0), 0);
        // 13350000000000000 us -> 13350000000 - 11644473600 = 1705526400
        assert_eq!(chromium_epoch_to_unix_secs(13_350_000_000_000_000), 1_705_526_400);

        let line = format_netscape_cookie_line(
            ".threads.com",
            "/",
            true,
            true,
            1_705_526_400,
            "sessionid",
            "val\twith\nnewline",
        );
        assert_eq!(
            line,
            "#HttpOnly_.threads.com\tTRUE\t/\tTRUE\t1705526400\tsessionid\tvalwithnewline\n"
        );
    }

    #[test]
    fn imports_raw_cookie_header_and_expands_threads_domains() {
        let root = std::env::temp_dir().join(format!(
            "omnifetch_import_raw_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let (path, stats) = normalize_and_import_cookies_text(
            "Cookie: sessionid=abc123; csrftoken=xyz789;",
            "https://www.threads.com/login",
            &root,
        )
        .unwrap();
        assert!(Path::new(&path).exists());
        assert_eq!(stats.threads, 4); // .threads.com 與 .threads.net 各 2 筆
        let content = fs::read_to_string(&path).unwrap();
        assert!(content.contains(".threads.com\tTRUE\t/\tTRUE\t0\tsessionid\tabc123"));
        assert!(content.contains(".threads.net\tTRUE\t/\tTRUE\t0\tcsrftoken\txyz789"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn imports_netscape_cookies_text_directly() {
        let root = std::env::temp_dir().join(format!(
            "omnifetch_import_netscape_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let sample = "#HttpOnly_.instagram.com\tTRUE\t/\tTRUE\t0\tsessionid\tig_sec\n\
            .youtube.com\tTRUE\t/\tTRUE\t0\tVISITOR_INFO1_LIVE\tyt_vis\n";
        let (path, stats) = normalize_and_import_cookies_text(sample, "threads.com", &root).unwrap();
        assert!(Path::new(&path).exists());
        assert_eq!(stats.total, 2);
        assert_eq!(stats.instagram, 1);
        assert_eq!(stats.youtube, 1);
        let saved = fs::read_to_string(&path).unwrap();
        assert!(saved.starts_with("# Netscape HTTP Cookie File\n"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn merges_multiple_cookie_imports_and_updates_duplicates() {
        let root = std::env::temp_dir().join(format!(
            "omnifetch_import_merge_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));

        // 第一次貼上 Threads Cookie（A）
        let (_, stats_a) =
            normalize_and_import_cookies_text("sessionid=t1; csrftoken=c1", "threads.com", &root)
                .unwrap();
        assert_eq!(stats_a.threads, 4);

        // 第二次貼上 Instagram Cookie（B）應保留 A 並新增 B
        let (path, stats_ab) =
            normalize_and_import_cookies_text("sessionid=ig1", "instagram.com", &root).unwrap();
        assert_eq!(stats_ab.threads, 4);
        assert_eq!(stats_ab.instagram, 1);
        assert_eq!(stats_ab.total, 5);

        // 第三次更新 Threads 同名 Cookie 應覆蓋舊值而不產生重複列
        let (_, stats_upd) =
            normalize_and_import_cookies_text("sessionid=t2", "threads.com", &root).unwrap();
        assert_eq!(stats_upd.threads, 4);
        assert_eq!(stats_upd.instagram, 1);
        assert_eq!(stats_upd.total, 5);

        let saved = fs::read_to_string(&path).unwrap();
        assert!(saved.contains(".threads.com\tTRUE\t/\tTRUE\t0\tsessionid\tt2"));
        assert!(!saved.contains("sessionid\tt1"));
        assert!(saved.contains(".instagram.com\tTRUE\t/\tTRUE\t0\tsessionid\tig1"));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_invalid_or_empty_cookie_text() {
        let root = std::env::temp_dir().join("omnifetch_import_invalid_unused");
        assert!(normalize_and_import_cookies_text("   ", "threads.com", &root).is_err());
        assert!(normalize_and_import_cookies_text("not a cookie", "threads.com", &root).is_err());
        assert!(normalize_and_import_cookies_text("a=b", "invalid domain", &root).is_err());
    }
}
