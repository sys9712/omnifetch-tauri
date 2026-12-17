use regex::Regex;
use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, ACCEPT_LANGUAGE, COOKIE, USER_AGENT};
use serde_json::Value;
use std::collections::HashSet;
use std::fs;
use std::time::Duration;
use url::Url;

use crate::auth_cookies::parse_netscape_cookies;
use crate::debug_log::DebugLogService;
use crate::error_mapper::{AppErrorCode, EngineError};
use crate::models::{FormatOption, MediaInfo, PlaylistEntry};

#[derive(Debug, Clone)]
pub struct ParsedThreadsUrl {
    pub username: Option<String>,
    pub shortcode: Option<String>,
    pub clean_url: String,
}

pub fn is_threads_url(raw: &str) -> bool {
    let Ok(uri) = Url::parse(raw.trim()) else {
        return false;
    };
    let Some(host) = uri.host_str().map(str::to_lowercase) else {
        return false;
    };
    host == "threads.com"
        || host.ends_with(".threads.com")
        || host == "threads.net"
        || host.ends_with(".threads.net")
}

pub fn parse_threads_url(raw: &str) -> ParsedThreadsUrl {
    let trimmed = raw.trim();
    let Ok(uri) = Url::parse(trimmed) else {
        return ParsedThreadsUrl {
            username: None,
            shortcode: None,
            clean_url: trimmed.to_string(),
        };
    };

    let path = uri.path().trim_end_matches('/');
    let norm_path = if path.is_empty() { "/" } else { path };
    let clean_url = format!("https://www.threads.com{norm_path}");

    let post_re = Regex::new(r"(?i)/(?:@([^/]+)/post|t)/([A-Za-z0-9_-]+)").ok();
    let captures = post_re.as_ref().and_then(|re| re.captures(norm_path));

    ParsedThreadsUrl {
        username: captures
            .as_ref()
            .and_then(|c| c.get(1).map(|m| m.as_str().to_string())),
        shortcode: captures
            .as_ref()
            .and_then(|c| c.get(2).map(|m| m.as_str().to_string())),
        clean_url,
    }
}

pub async fn extract_threads_media(
    raw_url: &str,
    cookies_file: Option<&str>,
    proxy_url: Option<&str>,
    logger: &DebugLogService,
) -> Result<MediaInfo, EngineError> {
    let mut client_builder = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(25))
        .redirect(reqwest::redirect::Policy::limited(8));

    let has_proxy = proxy_url.map(|p| !p.trim().is_empty()).unwrap_or(false);
    if let Some(proxy) = proxy_url.map(str::trim).filter(|s| !s.is_empty()) {
        if let Ok(p) = reqwest::Proxy::all(proxy) {
            client_builder = client_builder.proxy(p);
        }
    }

    let client = client_builder
        .build()
        .map_err(|e| EngineError::new(AppErrorCode::Network, e.to_string()))?;

    let mut headers = default_headers();
    let mut has_cookies = false;
    if let Some(cf) = cookies_file.map(str::trim).filter(|s| !s.is_empty()) {
        if let Ok(content) = fs::read_to_string(cf) {
            if let Some(cookie_header) =
                parse_netscape_cookies(&content, &["threads.com", "threads.net", "instagram.com"])
            {
                if let Ok(hv) = HeaderValue::from_str(&cookie_header) {
                    headers.insert(COOKIE, hv);
                    has_cookies = true;
                }
            }
        }
    }

    let mut parsed = parse_threads_url(raw_url);
    logger.log_diagnostic(
        "THREADS",
        &format!(
            "extract start: cleanUrl={} user={} shortcode={} hasCookies={} hasProxy={}",
            parsed.clean_url,
            parsed.username.as_deref().unwrap_or("-"),
            parsed.shortcode.as_deref().unwrap_or("-"),
            has_cookies,
            has_proxy
        ),
    );

    if parsed.shortcode.is_none() {
        if let Ok(res) = client.get(&parsed.clean_url).headers(headers.clone()).send().await {
            let final_url = res.url().to_string();
            logger.log_diagnostic(
                "THREADS",
                &format!("redirect probe status={} final={final_url}", res.status().as_u16()),
            );
            if !final_url.is_empty() {
                parsed = parse_threads_url(&final_url);
            }
        }
    }

    let mut candidates = Vec::new();
    let embed_urls: Vec<String> = if let (Some(user), Some(code)) = (&parsed.username, &parsed.shortcode) {
        vec![
            format!("https://www.threads.com/@{user}/post/{code}/embed"),
            format!("https://www.threads.net/@{user}/post/{code}/embed"),
        ]
    } else if let Some(code) = &parsed.shortcode {
        vec![
            format!("https://www.threads.com/t/{code}/embed"),
            format!("https://www.threads.net/t/{code}/embed"),
        ]
    } else {
        Vec::new()
    };

    // 若已載入登入 Cookie，優先請求主貼文網址（/embed 端點常對匿名或邊緣請求直接回傳 429）
    if has_cookies {
        candidates.push(parsed.clean_url.clone());
        if parsed.clean_url.contains("threads.com") {
            candidates.push(parsed.clean_url.replacen("threads.com", "threads.net", 1));
        }
        candidates.extend(embed_urls);
    } else {
        candidates.extend(embed_urls);
        candidates.push(parsed.clean_url.clone());
        if parsed.clean_url.contains("threads.com") {
            candidates.push(parsed.clean_url.replacen("threads.com", "threads.net", 1));
        }
    }

    let mut diagnostics = Vec::new();
    let mut saw_network_error = false;
    let mut saw_login_wall = false;
    let mut saw_rate_limit = false;

    for target in &candidates {
        let is_embed = target.ends_with("/embed");
        let mut need_curl_fallback = false;
        let mut reqwest_got_429 = false;

        match client.get(target).headers(headers.clone()).send().await {
            Ok(res) => {
                let status = res.status().as_u16();
                let final_uri = res.url().to_string();
                let html = res.text().await.unwrap_or_default();

                if status == 429 {
                    reqwest_got_429 = true;
                    need_curl_fallback = true;
                    logger.log_diagnostic(
                        "THREADS",
                        &format!(
                            "reqwest RATE_LIMITED target={target} status=429 final={final_uri} len={}; trying curl OpenSSL fallback",
                            html.len()
                        ),
                    );
                } else if !html.is_empty() {
                    if let Some(info) = parse_html(
                        &html,
                        &parsed.clean_url,
                        parsed.shortcode.as_deref(),
                        parsed.username.as_deref(),
                    ) {
                        logger.log_diagnostic(
                            "THREADS",
                            &format!(
                                "reqwest SUCCESS target={target} status={status} len={} formats={} playlist={}",
                                html.len(),
                                info.video_formats.len(),
                                info.is_playlist
                            ),
                        );
                        return Ok(info);
                    }
                    if looks_like_login_wall(&html, &final_uri) {
                        saw_login_wall = true;
                    }
                    logger.log_diagnostic(
                        "THREADS",
                        &format!(
                            "reqwest MISS target={target} status={status} final={final_uri} len={} has_vv={} has_video={}",
                            html.len(),
                            html.contains("video_versions"),
                            html.contains("<video")
                        ),
                    );
                    diagnostics.push(format!("http({status}, len={})", html.len()));
                } else {
                    need_curl_fallback = true;
                    logger.log_diagnostic(
                        "THREADS",
                        &format!("reqwest EMPTY target={target} status={status} final={final_uri}"),
                    );
                    diagnostics.push(format!("http({status}, empty)"));
                }
            }
            Err(e) => {
                need_curl_fallback = true;
                saw_network_error = true;
                logger.log_diagnostic("THREADS", &format!("reqwest ERROR target={target} err={e}"));
                diagnostics.push("http(err)".to_string());
            }
        }

        // 桌面端備援：reqwest 使用 rustls 指紋較易觸發 Meta 邊緣節點 HTTP 429，
        // 改以系統 curl（OpenSSL / Schannel）重試同一目標；若主貼文頁面仍回傳 429 才立即中止。
        #[cfg(desktop)]
        if need_curl_fallback {
            let cookie_header = headers
                .get(COOKIE)
                .and_then(|v| v.to_str().ok());
            match fetch_via_curl(target, cookie_header, proxy_url).await {
                Some((curl_status, curl_html)) => {
                    if curl_status == 429 {
                        saw_rate_limit = true;
                        logger.log_diagnostic(
                            "THREADS",
                            &format!(
                                "curl RATE_LIMITED target={target} status=429 len={}",
                                curl_html.len()
                            ),
                        );
                        diagnostics.push(format!("curl(429, len={})", curl_html.len()));
                        if !is_embed {
                            break;
                        }
                        continue;
                    }
                    if !curl_html.is_empty() {
                        if let Some(info) = parse_html(
                            &curl_html,
                            &parsed.clean_url,
                            parsed.shortcode.as_deref(),
                            parsed.username.as_deref(),
                        ) {
                            logger.log_diagnostic(
                                "THREADS",
                                &format!(
                                    "curl SUCCESS target={target} status={curl_status} len={} formats={} playlist={}",
                                    curl_html.len(),
                                    info.video_formats.len(),
                                    info.is_playlist
                                ),
                            );
                            return Ok(info);
                        }
                        if looks_like_login_wall(&curl_html, target) {
                            saw_login_wall = true;
                        }
                        diagnostics.push(format!("curl({curl_status}, len={})", curl_html.len()));
                    } else {
                        diagnostics.push(format!("curl({curl_status}, empty)"));
                    }
                }
                None => {
                    if reqwest_got_429 {
                        saw_rate_limit = true;
                        diagnostics.push("http(429, len=0)".to_string());
                        if !is_embed {
                            break;
                        }
                    }
                }
            }
        }

        #[cfg(not(desktop))]
        if reqwest_got_429 {
            saw_rate_limit = true;
            diagnostics.push("http(429, len=0)".to_string());
            if !is_embed {
                break;
            }
        }
    }

    let summary = diagnostics.join(", ");
    if saw_rate_limit {
        return Err(EngineError::new(
            AppErrorCode::RateLimited,
            format!(
                "Threads returned HTTP 429 Too Many Requests ({summary}). Use Built-in Login / Browser Cookie Sync / cookies.txt in Settings or retry via proxy."
            ),
        ));
    }
    if saw_login_wall {
        return Err(EngineError::new(
            AppErrorCode::LoginRequired,
            format!("Threads post requires login or cookies ({summary})."),
        ));
    }
    if saw_network_error && diagnostics.iter().all(|d| d.contains("err")) {
        return Err(EngineError::new(
            AppErrorCode::Network,
            format!("Unable to reach Threads ({summary})."),
        ));
    }

    Err(EngineError::new(
        AppErrorCode::Unavailable,
        format!("Could not extract public video from Threads post ({summary})."),
    ))
}

pub fn parse_html(
    html: &str,
    original_url: &str,
    shortcode: Option<&str>,
    fallback_username: Option<&str>,
) -> Option<MediaInfo> {
    if let Some(info) =
        extract_from_embedded_json(html, original_url, shortcode, fallback_username)
    {
        return Some(info);
    }

    let mut video_urls = extract_video_tag_urls(html);
    let og_title = extract_meta_content(html, "og:title");
    let og_image = extract_meta_content(html, "og:image");
    let og_video = extract_meta_content(html, "og:video:secure_url")
        .or_else(|| extract_meta_content(html, "og:video"));

    if let Some(v) = og_video.filter(|s| !s.is_empty()) {
        if !video_urls.contains(&v) {
            video_urls.push(v);
        }
    }

    if video_urls.is_empty() {
        video_urls = extract_escaped_mp4_urls(html);
    }
    if video_urls.is_empty() {
        return None;
    }

    let title = clean_title(og_title.as_deref(), fallback_username, shortcode);
    let uploader = fallback_username.map(|u| format!("@{u}"));
    let id = shortcode.unwrap_or(original_url).to_string();

    if video_urls.len() > 1 {
        let entries = video_urls
            .iter()
            .enumerate()
            .map(|(i, u)| PlaylistEntry {
                id: format!("{}_{}", shortcode.unwrap_or("threads"), i + 1),
                url: u.clone(),
                title: format!("{title} ({})", i + 1),
                thumbnail_url: og_image.clone(),
                uploader: uploader.clone(),
                duration_secs: None,
            })
            .collect();
        return Some(MediaInfo {
            id,
            url: original_url.to_string(),
            title,
            uploader,
            extractor: Some("Threads".into()),
            duration_secs: None,
            thumbnail_url: og_image,
            is_playlist: true,
            entries,
            video_formats: vec![],
            audio_formats: vec![],
            subtitles: vec![],
        });
    }

    let direct_mp4 = video_urls.into_iter().next()?;
    Some(MediaInfo {
        id,
        url: direct_mp4.clone(),
        title,
        uploader,
        extractor: Some("Threads".into()),
        duration_secs: None,
        thumbnail_url: og_image,
        is_playlist: false,
        entries: vec![],
        video_formats: vec![FormatOption {
            format_id: "threads_hd".into(),
            ext: "mp4".into(),
            resolution: "HD".into(),
            width: None,
            height: None,
            fps: None,
            vcodec: Some("avc1".into()),
            acodec: Some("mp4a".into()),
            tbr_kbps: None,
            abr_kbps: None,
            filesize_bytes: None,
            is_audio_only: false,
            is_video_only: false,
            direct_url: Some(direct_mp4),
        }],
        audio_formats: vec![],
        subtitles: vec![],
    })
}

fn extract_from_embedded_json(
    html: &str,
    original_url: &str,
    shortcode: Option<&str>,
    fallback_username: Option<&str>,
) -> Option<MediaInfo> {
    let script_re = Regex::new(r#"(?is)<script[^>]*type=["']application/json["'][^>]*>(.*?)</script>"#).ok()?;
    let mut matched_post: Option<Value> = None;
    let mut fallback_post: Option<Value> = None;

    for cap in script_re.captures_iter(html) {
        let Some(body) = cap.get(1).map(|m| m.as_str()) else {
            continue;
        };
        if !body.contains("video_versions") {
            continue;
        }
        let Ok(decoded) = serde_json::from_str::<Value>(body) else {
            continue;
        };
        walk_json(&decoded, &mut |map| {
            if resolve_media_container(map).is_none() {
                return;
            }
            let code = map.get("code").and_then(Value::as_str);
            if let (Some(sc), Some(c)) = (shortcode, code) {
                if sc == c && matched_post.is_none() {
                    matched_post = Some(Value::Object(map.clone()));
                    return;
                }
            }
            if fallback_post.is_none() {
                fallback_post = Some(Value::Object(map.clone()));
            }
        });
        if matched_post.is_some() {
            break;
        }
    }

    let post_val = matched_post.or(fallback_post)?;
    let post = post_val.as_object()?;
    let media_host = resolve_media_container(post).unwrap_or(post);

    let username = post
        .get("user")
        .or_else(|| media_host.get("user"))
        .and_then(|u| u.get("username"))
        .and_then(Value::as_str)
        .or(fallback_username);

    let caption = post
        .get("caption")
        .or_else(|| media_host.get("caption"))
        .and_then(|c| c.get("text"))
        .and_then(Value::as_str);

    let post_code = post.get("code").and_then(Value::as_str);
    let title = clean_title(caption, username, shortcode.or(post_code));
    let thumb = extract_thumbnail(media_host).or_else(|| extract_thumbnail(post));
    let uploader = username.map(|u| format!("@{u}"));
    let id = shortcode.or(post_code).unwrap_or(original_url).to_string();

    if let Some(carousel) = media_host.get("carousel_media").and_then(Value::as_array) {
        let mut entries = Vec::new();
        for (i, item) in carousel.iter().enumerate() {
            let formats = item
                .get("video_versions")
                .map(parse_video_versions)
                .unwrap_or_default();
            if let Some(first) = formats.first() {
                if let Some(direct) = &first.direct_url {
                    entries.push(PlaylistEntry {
                        id: format!("{}_{}", post_code.unwrap_or("threads"), i + 1),
                        url: direct.clone(),
                        title: format!("{title} ({})", i + 1),
                        thumbnail_url: item
                            .as_object()
                            .and_then(extract_thumbnail)
                            .or_else(|| thumb.clone()),
                        uploader: uploader.clone(),
                        duration_secs: None,
                    });
                }
            }
        }
        if entries.len() > 1 {
            return Some(MediaInfo {
                id,
                url: original_url.to_string(),
                title,
                uploader,
                extractor: Some("Threads".into()),
                duration_secs: None,
                thumbnail_url: thumb,
                is_playlist: true,
                entries,
                video_formats: vec![],
                audio_formats: vec![],
                subtitles: vec![],
            });
        } else if entries.len() == 1 {
            let first = entries.into_iter().next()?;
            return Some(MediaInfo {
                id,
                url: first.url.clone(),
                title,
                uploader,
                extractor: Some("Threads".into()),
                duration_secs: None,
                thumbnail_url: first.thumbnail_url.or(thumb),
                is_playlist: false,
                entries: vec![],
                video_formats: vec![FormatOption {
                    format_id: "threads_hd".into(),
                    ext: "mp4".into(),
                    resolution: "HD".into(),
                    width: None,
                    height: None,
                    fps: None,
                    vcodec: Some("avc1".into()),
                    acodec: Some("mp4a".into()),
                    tbr_kbps: None,
                    abr_kbps: None,
                    filesize_bytes: None,
                    is_audio_only: false,
                    is_video_only: false,
                    direct_url: Some(first.url),
                }],
                audio_formats: vec![],
                subtitles: vec![],
            });
        }
    }

    let formats = media_host
        .get("video_versions")
        .map(parse_video_versions)
        .unwrap_or_default();
    let best_url = formats.first()?.direct_url.clone()?;

    Some(MediaInfo {
        id,
        url: best_url,
        title,
        uploader,
        extractor: Some("Threads".into()),
        duration_secs: None,
        thumbnail_url: thumb,
        is_playlist: false,
        entries: vec![],
        video_formats: formats,
        audio_formats: vec![],
        subtitles: vec![],
    })
}

fn resolve_media_container(map: &serde_json::Map<String, Value>) -> Option<&serde_json::Map<String, Value>> {
    if has_video_payload(map) {
        return Some(map);
    }
    let text_post_info = map.get("text_post_app_info")?.as_object()?;
    if let Some(share_info) = text_post_info.get("share_info").and_then(Value::as_object) {
        for key in ["quoted_post", "reposted_post"] {
            if let Some(nested) = share_info.get(key).and_then(Value::as_object) {
                if has_video_payload(nested) {
                    return Some(nested);
                }
            }
        }
    }
    if let Some(inline) = text_post_info
        .get("linked_inline_media")
        .and_then(Value::as_object)
    {
        if has_video_payload(inline) {
            return Some(inline);
        }
    }
    None
}

fn has_video_payload(map: &serde_json::Map<String, Value>) -> bool {
    if map
        .get("video_versions")
        .and_then(Value::as_array)
        .map(|a| !a.is_empty())
        .unwrap_or(false)
    {
        return true;
    }
    if let Some(carousel) = map.get("carousel_media").and_then(Value::as_array) {
        return carousel.iter().any(|item| {
            item.get("video_versions")
                .and_then(Value::as_array)
                .map(|a| !a.is_empty())
                .unwrap_or(false)
        });
    }
    false
}

fn parse_video_versions(raw: &Value) -> Vec<FormatOption> {
    let Some(arr) = raw.as_array() else {
        return vec![];
    };
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for (i, item) in arr.iter().enumerate() {
        let Some(url) = item.get("url").and_then(Value::as_str) else {
            continue;
        };
        if url.is_empty() || !seen.insert(url.to_string()) {
            continue;
        }
        let width = item.get("width").and_then(Value::as_u64).map(|v| v as u32);
        let height = item.get("height").and_then(Value::as_u64).map(|v| v as u32);
        let resolution = match (width, height) {
            (Some(w), Some(h)) => format!("{w}x{h}"),
            (None, Some(h)) => format!("{h}p"),
            _ => "MP4".into(),
        };
        out.push(FormatOption {
            format_id: format!("threads_{}", height.unwrap_or((i + 1) as u32)),
            ext: "mp4".into(),
            resolution,
            width,
            height,
            fps: None,
            vcodec: Some("avc1".into()),
            acodec: Some("mp4a".into()),
            tbr_kbps: None,
            abr_kbps: None,
            filesize_bytes: None,
            is_audio_only: false,
            is_video_only: false,
            direct_url: Some(url.to_string()),
        });
    }
    out.sort_by_key(|a| std::cmp::Reverse(a.height.unwrap_or(0)));
    out
}

fn extract_thumbnail(map: &serde_json::Map<String, Value>) -> Option<String> {
    map.get("image_versions2")?
        .get("candidates")?
        .as_array()?
        .first()?
        .get("url")?
        .as_str()
        .map(str::to_string)
}

fn walk_json<F: FnMut(&serde_json::Map<String, Value>)>(node: &Value, visit: &mut F) {
    match node {
        Value::Object(map) => {
            visit(map);
            for v in map.values() {
                walk_json(v, visit);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                walk_json(item, visit);
            }
        }
        _ => {}
    }
}

fn extract_video_tag_urls(html: &str) -> Vec<String> {
    let Ok(re) = Regex::new(r#"(?i)<(?:video|source)[^>]+src=["'](https?://[^"']+)["']"#) else {
        return vec![];
    };
    let mut seen = HashSet::new();
    let mut urls = Vec::new();
    for cap in re.captures_iter(html) {
        if let Some(m) = cap.get(1) {
            let unescaped = unescape_html(m.as_str());
            if seen.insert(unescaped.clone()) {
                urls.push(unescaped);
            }
        }
    }
    urls
}

fn extract_escaped_mp4_urls(html: &str) -> Vec<String> {
    let Ok(re) = Regex::new(
        r#"(?i)"url"\s*:\s*"(https?:\\?/\\?/[^"]*?(?:cdninstagram\.com|fbcdn\.net)[^"]*?\.mp4[^"]*)""#,
    ) else {
        return vec![];
    };
    let mut seen = HashSet::new();
    let mut urls = Vec::new();
    for cap in re.captures_iter(html) {
        if let Some(m) = cap.get(1) {
            let unescaped = unescape_html(
                &m.as_str()
                    .replace(r"\/", "/")
                    .replace(r"\u0026", "&")
                    .replace(r"\u003d", "="),
            );
            if seen.insert(unescaped.clone()) {
                urls.push(unescaped);
            }
        }
    }
    urls
}

fn extract_meta_content(html: &str, property: &str) -> Option<String> {
    let esc = regex::escape(property);
    let r1 = Regex::new(&format!(
        r#"(?i)<meta[^>]+property=["']{esc}["'][^>]+content=["']([^"']+)["']"#
    ))
    .ok()?;
    let r2 = Regex::new(&format!(
        r#"(?i)<meta[^>]+content=["']([^"']+)["'][^>]+property=["']{esc}["']"#
    ))
    .ok()?;
    let raw = r1
        .captures(html)
        .or_else(|| r2.captures(html))?
        .get(1)?
        .as_str();
    Some(unescape_html(raw))
}

fn unescape_html(input: &str) -> String {
    input
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#x27;", "'")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}

fn clean_title(raw: Option<&str>, fallback_username: Option<&str>, shortcode: Option<&str>) -> String {
    let collapsed = raw
        .unwrap_or("")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if !collapsed.is_empty() {
        if collapsed.chars().count() > 90 {
            let prefix: String = collapsed.chars().take(89).collect();
            return format!("{prefix}…");
        }
        return collapsed;
    }
    match (fallback_username, shortcode) {
        (Some(u), Some(s)) => format!("@{u} - {s}"),
        (_, Some(s)) => s.to_string(),
        _ => "Threads Video".to_string(),
    }
}

fn looks_like_login_wall(html: &str, final_url: &str) -> bool {
    if final_url.contains("/login") {
        return true;
    }
    let lower = html.to_lowercase();
    lower.contains("log in to threads")
        && !lower.contains("video_versions")
        && !lower.contains("<video")
}

fn default_headers() -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(
        USER_AGENT,
        HeaderValue::from_static(
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
        ),
    );
    headers.insert(
        ACCEPT,
        HeaderValue::from_static(
            "text/html,application/xhtml+xml,application/xml;q=0.9,image/avif,image/webp,*/*;q=0.8",
        ),
    );
    headers.insert(
        ACCEPT_LANGUAGE,
        HeaderValue::from_static("zh-TW,zh;q=0.9,en-US;q=0.8,en;q=0.7"),
    );
    headers.insert("Sec-Fetch-Site", HeaderValue::from_static("none"));
    headers.insert("Sec-Fetch-Mode", HeaderValue::from_static("navigate"));
    headers.insert("Sec-Fetch-User", HeaderValue::from_static("?1"));
    headers.insert("Sec-Fetch-Dest", HeaderValue::from_static("document"));
    headers.insert("Upgrade-Insecure-Requests", HeaderValue::from_static("1"));
    headers
}

/// 透過系統內建 `curl`（OpenSSL / Schannel）擷取頁面 HTML：
/// 用途：在 `reqwest`（rustls）因 TLS 指紋遭 Meta 邊緣節點回傳 HTTP 429 時作為備援。
#[cfg(desktop)]
async fn fetch_via_curl(
    url: &str,
    cookie_header: Option<&str>,
    proxy_url: Option<&str>,
) -> Option<(u16, String)> {
    let mut cmd = tokio::process::Command::new("curl");
    cmd.args([
        "-sSL",
        "--max-time",
        "20",
        "-A",
        "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
        "-H",
        "Accept: text/html,application/xhtml+xml,application/xml;q=0.9,image/avif,image/webp,*/*;q=0.8",
        "-H",
        "Accept-Language: zh-TW,zh;q=0.9,en-US;q=0.8,en;q=0.7",
        "-H",
        "Sec-Fetch-Site: none",
        "-H",
        "Sec-Fetch-Mode: navigate",
        "-H",
        "Sec-Fetch-Dest: document",
        "-w",
        "\n__OMNI_STATUS__:%{http_code}",
    ]);
    if let Some(cookie) = cookie_header.map(str::trim).filter(|s| !s.is_empty()) {
        cmd.arg("-b").arg(cookie);
    }
    if let Some(proxy) = proxy_url.map(str::trim).filter(|s| !s.is_empty()) {
        cmd.arg("-x").arg(proxy);
    }
    cmd.arg(url);

    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(0x08000000);
    }

    let out = cmd.output().await.ok()?;
    let raw = String::from_utf8_lossy(&out.stdout);
    let marker = "\n__OMNI_STATUS__:";
    if let Some(idx) = raw.rfind(marker) {
        let body = raw[..idx].to_string();
        let status = raw[idx + marker.len()..].trim().parse::<u16>().unwrap_or(0);
        if status > 0 {
            return Some((status, body));
        }
    }
    if !raw.trim().is_empty() {
        return Some((200, raw.into_owned()));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_url_and_strips_tracking_params() {
        let sample = "https://www.threads.com/@kumamoto_kh/post/DgzYrXLnczQ?xmt=AQG0Wbeh&slof=1";
        assert!(is_threads_url(sample));
        assert!(is_threads_url("https://www.threads.net/t/ABC123"));
        assert!(!is_threads_url("https://www.youtube.com/watch?v=123"));
        let parsed = parse_threads_url(sample);
        assert_eq!(parsed.username.as_deref(), Some("kumamoto_kh"));
        assert_eq!(parsed.shortcode.as_deref(), Some("DgzYrXLnczQ"));
        assert_eq!(parsed.clean_url, "https://www.threads.com/@kumamoto_kh/post/DgzYrXLnczQ");
    }

    #[test]
    fn extracts_quoted_post_and_escaped_mp4_fallback() {
        let payload = serde_json::json!({
            "data": {
                "post": {
                    "code": "Quote1",
                    "user": { "username": "reposter" },
                    "caption": { "text": "Clip caption" },
                    "text_post_app_info": {
                        "share_info": {
                            "quoted_post": {
                                "video_versions": [{
                                    "url": "https://scontent.cdninstagram.com/quoted.mp4",
                                    "width": 720,
                                    "height": 1280
                                }]
                            }
                        }
                    }
                }
            }
        });
        let html = format!(r#"<script type="application/json" data-sjs>{payload}</script>"#);
        let info = parse_html(&html, "https://www.threads.com/@reposter/post/Quote1", Some("Quote1"), Some("reposter")).unwrap();
        assert_eq!(info.url, "https://scontent.cdninstagram.com/quoted.mp4");
        assert_eq!(info.video_formats[0].height, Some(1280));

        let broken = r#"<script type="application/json">{"bad": [{"url":"https:\/\/scontent-tpe1-1.cdninstagram.com\/o1\/clip.mp4?a=1\u0026b=2"}</script>"#;
        let fallback = parse_html(broken, "https://www.threads.com/@u/post/X", Some("X"), Some("u")).unwrap();
        assert_eq!(fallback.url, "https://scontent-tpe1-1.cdninstagram.com/o1/clip.mp4?a=1&b=2");
    }
}
