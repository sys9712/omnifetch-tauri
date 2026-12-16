use std::collections::BTreeMap;
#[cfg(any(desktop, test))]
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::models::{AppSettings, AuthCookieMode, BrowserSource};

#[derive(Debug, Clone)]
pub struct ResolvedAuth {
    pub cookies_file: Option<String>,
    pub cookies_from_browser: Option<BrowserSource>,
}

pub fn session_cookies_path(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join("auth").join("session_cookies.txt")
}

pub fn browser_export_cookies_path(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join("auth").join("browser_sync_cookies.txt")
}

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
        AuthCookieMode::InAppWebView => {
            let session = session_cookies_path(app_data_dir);
            ResolvedAuth {
                cookies_file: if session.exists() {
                    Some(session.to_string_lossy().into_owned())
                } else {
                    None
                },
                cookies_from_browser: None,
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

pub fn count_session_cookies(app_data_dir: &Path) -> usize {
    let path = session_cookies_path(app_data_dir);
    let Ok(content) = fs::read_to_string(path) else {
        return 0;
    };
    content
        .lines()
        .filter(|l| {
            let t = l.trim();
            !t.is_empty() && (!t.starts_with('#') || t.starts_with("#HttpOnly_"))
        })
        .count()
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

#[cfg(any(desktop, test))]
#[derive(Debug, Clone)]
pub struct CookieEntry {
    pub domain: String,
    pub path: String,
    pub secure: bool,
    pub http_only: bool,
    pub expires: i64,
    pub name: String,
    pub value: String,
}

#[cfg(any(desktop, test))]
pub fn write_netscape_cookies_file(path: &Path, entries: &[CookieEntry]) -> Result<usize, String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    let mut out = String::from("# Netscape HTTP Cookie File\n");
    let mut seen: HashSet<(String, String)> = HashSet::new();
    let mut count = 0usize;

    // Preserve any existing cookies that are not overwritten by incoming entries.
    let mut merged: Vec<CookieEntry> = Vec::new();
    for entry in entries {
        let domain_norm = if entry.domain.starts_with('.') {
            entry.domain.clone()
        } else {
            format!(".{}", entry.domain.trim_start_matches("www."))
        };
        if seen.insert((domain_norm.clone(), entry.name.clone())) {
            let mut cloned = entry.clone();
            cloned.domain = domain_norm;
            merged.push(cloned);
        }
    }

    if let Ok(existing) = fs::read_to_string(path) {
        for raw_line in existing.lines() {
            let trimmed = raw_line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let (http_only, norm) = match trimmed.strip_prefix("#HttpOnly_") {
                Some(rest) => (true, rest),
                None => (false, trimmed),
            };
            if norm.starts_with('#') {
                continue;
            }
            let parts: Vec<&str> = norm.split('\t').collect();
            if parts.len() < 7 {
                continue;
            }
            let domain = parts[0].to_string();
            let name = parts[5].to_string();
            if seen.insert((domain.clone(), name.clone())) {
                merged.push(CookieEntry {
                    domain,
                    path: parts[2].to_string(),
                    secure: parts[3].eq_ignore_ascii_case("TRUE"),
                    http_only,
                    expires: parts[4].parse::<i64>().unwrap_or(0),
                    name,
                    value: parts[6].to_string(),
                });
            }
        }
    }

    for entry in &merged {
        let prefix = if entry.http_only { "#HttpOnly_" } else { "" };
        let secure_flag = if entry.secure { "TRUE" } else { "FALSE" };
        out.push_str(&format!(
            "{prefix}{}\tTRUE\t{}\t{}\t{}\t{}\t{}\n",
            entry.domain, entry.path, secure_flag, entry.expires, entry.name, entry.value
        ));
        count += 1;
    }

    fs::write(path, out).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }
    Ok(count)
}

pub fn clear_session_cookies(app_data_dir: &Path) -> Result<(), String> {
    let path = session_cookies_path(app_data_dir);
    if path.exists() {
        fs::remove_file(path).map_err(|e| e.to_string())?;
    }
    let exported = browser_export_cookies_path(app_data_dir);
    if exported.exists() {
        let _ = fs::remove_file(exported);
    }
    Ok(())
}

pub fn default_domains_for_login_url(login_url: &str) -> Vec<&'static str> {
    let lower = login_url.to_lowercase();
    if lower.contains("threads") || lower.contains("instagram") {
        vec![
            "https://www.threads.com",
            "https://www.threads.net",
            "https://www.instagram.com",
        ]
    } else if lower.contains("youtube") || lower.contains("google") {
        vec!["https://www.youtube.com", "https://accounts.google.com"]
    } else if lower.contains("x.com") || lower.contains("twitter") {
        vec!["https://x.com", "https://twitter.com"]
    } else if lower.contains("bilibili") {
        vec!["https://www.bilibili.com", "https://passport.bilibili.com"]
    } else {
        vec![
            "https://www.threads.com",
            "https://www.instagram.com",
            "https://www.youtube.com",
            "https://x.com",
            "https://www.bilibili.com",
        ]
    }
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
    fn merges_and_writes_netscape_cookies_file() {
        let dir = std::env::temp_dir().join(format!("omnifetch_cookie_test_{}", uuid::Uuid::new_v4()));
        let file = dir.join("session_cookies.txt");
        let entries = vec![CookieEntry {
            domain: "www.threads.com".into(),
            path: "/".into(),
            secure: true,
            http_only: true,
            expires: 0,
            name: "sessionid".into(),
            value: "xyz".into(),
        }];
        let n = write_netscape_cookies_file(&file, &entries).unwrap();
        assert_eq!(n, 1);
        let content = fs::read_to_string(&file).unwrap();
        assert!(content.contains("#HttpOnly_.threads.com"));
        let _ = fs::remove_dir_all(&dir);
    }
}
