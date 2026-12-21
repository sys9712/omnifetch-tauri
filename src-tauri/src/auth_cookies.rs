use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::models::{
    AppSettings, AuthCookieMode, BrowserSource, CookieDomainStats, DetectedBrowserInfo,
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

/// 依據作業系統慣例掃描本機已安裝的主流瀏覽器與設定檔數量。
///
/// 用途說明：讓設定頁的瀏覽器下拉選單只強調已安裝的瀏覽器，並於未安裝時協助排錯。
///
/// 設計思路：
/// 1. 分別針對 macOS / Linux / Windows 解析 Chrome、Edge、Firefox、Brave、Safari、Chromium 的設定檔目錄。
/// 2. Firefox 掃描含 `cookies.sqlite` 的子資料夾數；Chromium 系瀏覽器計算 `Default` 與 `Profile *` 數。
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

/// 檢查單一瀏覽器於目前作業系統的設定檔目錄與 Profile 數量。
fn inspect_browser_installation(browser: BrowserSource) -> (bool, usize) {
    #[cfg(not(desktop))]
    {
        let _ = browser;
        return (false, 0);
    }

    #[cfg(desktop)]
    {
        let Some(home) = dirs::home_dir() else {
            return (false, 0);
        };

        // 步驟 1：針對 Safari（僅 macOS 支援）直接檢查專屬 BinaryCookies 與目錄權限路徑
        if matches!(browser, BrowserSource::Safari) {
            #[cfg(target_os = "macos")]
            {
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

        // 步驟 2：針對 Firefox 掃描含 cookies.sqlite 的設定檔目錄數量
        if matches!(browser, BrowserSource::Firefox) {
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

            let mut count = 0usize;
            for dir in candidates {
                if let Ok(entries) = fs::read_dir(dir) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path.is_dir() && path.join("cookies.sqlite").exists() {
                            count += 1;
                        }
                    }
                }
            }
            return (count > 0, count);
        }

        // 步驟 3：針對 Chromium 核心瀏覽器統計 Default 與 Profile * 設定檔
        let mut bases: Vec<PathBuf> = Vec::new();
        #[cfg(target_os = "macos")]
        {
            match browser {
                BrowserSource::Chrome => {
                    bases.push(home.join("Library/Application Support/Google/Chrome"))
                }
                BrowserSource::Edge => {
                    bases.push(home.join("Library/Application Support/Microsoft Edge"))
                }
                BrowserSource::Brave => {
                    bases.push(home.join("Library/Application Support/BraveSoftware/Brave-Browser"))
                }
                BrowserSource::Chromium => {
                    bases.push(home.join("Library/Application Support/Chromium"))
                }
                _ => {}
            }
        }
        #[cfg(target_os = "linux")]
        {
            match browser {
                BrowserSource::Chrome => bases.push(home.join(".config/google-chrome")),
                BrowserSource::Edge => bases.push(home.join(".config/microsoft-edge")),
                BrowserSource::Brave => {
                    bases.push(home.join(".config/BraveSoftware/Brave-Browser"))
                }
                BrowserSource::Chromium => {
                    bases.push(home.join(".config/chromium"));
                    bases.push(home.join("snap/chromium/common/chromium"));
                }
                _ => {}
            }
        }
        #[cfg(target_os = "windows")]
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            let root = PathBuf::from(local);
            match browser {
                BrowserSource::Chrome => bases.push(root.join("Google/Chrome/User Data")),
                BrowserSource::Edge => bases.push(root.join("Microsoft/Edge/User Data")),
                BrowserSource::Brave => {
                    bases.push(root.join("BraveSoftware/Brave-Browser/User Data"))
                }
                BrowserSource::Chromium => bases.push(root.join("Chromium/User Data")),
                _ => {}
            }
        }

        let mut profile_count = 0usize;
        let mut dir_found = false;
        for base in bases {
            if !base.exists() {
                continue;
            }
            dir_found = true;
            if let Ok(entries) = fs::read_dir(&base) {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    let p = entry.path();
                    if p.is_dir()
                        && (name == "Default" || name.starts_with("Profile "))
                        && (p.join("Cookies").exists() || p.join("Network").join("Cookies").exists())
                    {
                        profile_count += 1;
                    }
                }
            }
        }
        (dir_found || profile_count > 0, profile_count)
    }
}

/// 自動掃描系統下載資料夾或程式下載目錄中最新匯出的 `cookies.txt` 檔案。
///
/// 用途說明：協助瀏覽器無法直接解密鑰匙圈的使用者，一鍵套用透過擴充套件匯出的 Netscape Cookie 檔。
///
/// 設計思路：
/// 1. 優先檢查標準檔名 `cookies.txt`，其次掃描含 `cookies` 且副檔名為 `.txt` 的最新檔案。
/// 2. 讀取內容並透過 `analyze_netscape_cookies` 驗證至少包含 1 筆有效 Cookie，避免誤選其他文字檔。
///
/// 使用方式：傳入使用者的下載目錄路徑（可為空），找到合法檔案時回傳完整路徑字串。
pub fn scan_downloads_cookies_txt(preferred_download_dir: &str) -> Option<String> {
    let mut search_dirs: Vec<PathBuf> = Vec::new();
    if let Some(sys_dl) = dirs::download_dir() {
        search_dirs.push(sys_dl);
    }
    if !preferred_download_dir.trim().is_empty() {
        let pref = PathBuf::from(preferred_download_dir.trim());
        if !search_dirs.contains(&pref) {
            search_dirs.push(pref);
        }
    }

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
}
