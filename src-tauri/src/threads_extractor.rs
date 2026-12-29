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

    // 讀取 Netscape cookies 檔案內容，並依目標網域（threads.com / threads.net）各自抽取；
    // 嚴格避免混入 instagram.com 的 csrftoken / sessionid，否則 Threads 會回傳 404 或 429。
    let cookies_content = cookies_file
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|cf| fs::read_to_string(cf).ok());
    let cookies_for_com = cookies_content
        .as_deref()
        .and_then(|c| parse_netscape_cookies(c, &["threads.com"]));
    let cookies_for_net = cookies_content
        .as_deref()
        .and_then(|c| parse_netscape_cookies(c, &["threads.net"]));
    let has_cookies = cookies_for_com.is_some() || cookies_for_net.is_some();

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

    // 步驟 1：若為 /share/<id> 等尚未包含貼文 shortcode 的短網址，先用無 Cookie 的簡潔 SSR 標頭追蹤 302 轉址
    // 註：Meta 對帶有混雜 Cookie 或偽裝標頭的 /share/ 請求可能直接回傳 404，因此優先匿名解析真實貼文路徑。
    if parsed.shortcode.is_none() {
        let ssr_headers = ssr_embed_headers();
        if let Ok(res) = client.get(&parsed.clean_url).headers(ssr_headers).send().await {
            let status = res.status().as_u16();
            let final_url = res.url().to_string();
            logger.log_diagnostic(
                "THREADS",
                &format!("redirect probe (ssr) status={status} final={final_url}"),
            );
            if status < 400 && !final_url.is_empty() {
                let probed = parse_threads_url(&final_url);
                if probed.shortcode.is_some() {
                    parsed = probed;
                }
            }
        }

        // 若 reqwest 受 TLS 指紋限制未能成功導向真實貼文網址，於桌面端改用系統 curl（OpenSSL）解析轉址
        #[cfg(desktop)]
        if parsed.shortcode.is_none() {
            if let Some((c_status, final_url)) =
                resolve_redirect_via_curl(&parsed.clean_url, proxy_url).await
            {
                logger.log_diagnostic(
                    "THREADS",
                    &format!("redirect probe (curl) status={c_status} final={final_url}"),
                );
                let probed = parse_threads_url(&final_url);
                if probed.shortcode.is_some() {
                    parsed = probed;
                }
            }
        }
    }

    // 步驟 2：組裝候選請求策略清單
    // 1) /embed 搭配精簡 SSR 標頭（無 Cookie / 無 Chrome Sec-Fetch-*）：Threads 會直接回傳含 <video> 的 44KB HTML
    // 2) 若有該網域的 Cookie，再以瀏覽器標頭存取主貼文（支援私密或需登入貼文）
    // 3) 若僅有 /share/ 等尚未解析之連結，也補上 SSR / 瀏覽器請求嘗試
    struct CandidateReq {
        url: String,
        use_ssr_headers: bool,
        use_cookies: bool,
    }

    let mut candidates: Vec<CandidateReq> = Vec::new();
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

    for u in &embed_urls {
        candidates.push(CandidateReq {
            url: u.clone(),
            use_ssr_headers: true,
            use_cookies: false,
        });
    }

    if has_cookies {
        candidates.push(CandidateReq {
            url: parsed.clean_url.clone(),
            use_ssr_headers: false,
            use_cookies: true,
        });
        if parsed.clean_url.contains("threads.com") {
            candidates.push(CandidateReq {
                url: parsed.clean_url.replacen("threads.com", "threads.net", 1),
                use_ssr_headers: false,
                use_cookies: true,
            });
        }
        for u in &embed_urls {
            candidates.push(CandidateReq {
                url: u.clone(),
                use_ssr_headers: false,
                use_cookies: true,
            });
        }
    }

    candidates.push(CandidateReq {
        url: parsed.clean_url.clone(),
        use_ssr_headers: true,
        use_cookies: false,
    });
    if parsed.clean_url.contains("threads.com") {
        candidates.push(CandidateReq {
            url: parsed.clean_url.replacen("threads.com", "threads.net", 1),
            use_ssr_headers: true,
            use_cookies: false,
        });
    }

    let mut diagnostics = Vec::new();
    let mut saw_network_error = false;
    let mut saw_login_wall = false;
    let mut saw_rate_limit = false;

    for cand in &candidates {
        let target = &cand.url;
        let is_embed = target.ends_with("/embed");
        let mut req_headers = if cand.use_ssr_headers {
            ssr_embed_headers()
        } else {
            default_headers()
        };

        let cookie_str = if cand.use_cookies {
            if target.contains("threads.net") {
                cookies_for_net.as_deref()
            } else {
                cookies_for_com.as_deref()
            }
        } else {
            None
        };
        if let Some(cs) = cookie_str {
            if let Ok(hv) = HeaderValue::from_str(cs) {
                req_headers.insert(COOKIE, hv);
            }
        }

        let mut need_curl_fallback = false;
        let mut reqwest_got_429 = false;

        match client.get(target).headers(req_headers).send().await {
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
                            "reqwest RATE_LIMITED target={target} ssr={} cookies={} status=429 final={final_uri} len={}; trying curl fallback",
                            cand.use_ssr_headers,
                            cookie_str.is_some(),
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
                                "reqwest SUCCESS target={target} ssr={} status={status} len={} formats={} playlist={}",
                                cand.use_ssr_headers,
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
                    if cand.use_ssr_headers && status >= 400 {
                        need_curl_fallback = true;
                    }
                    logger.log_diagnostic(
                        "THREADS",
                        &format!(
                            "reqwest MISS target={target} ssr={} status={status} final={final_uri} len={} has_vv={} has_video={}",
                            cand.use_ssr_headers,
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
                        &format!(
                            "reqwest EMPTY target={target} ssr={} status={status} final={final_uri}",
                            cand.use_ssr_headers
                        ),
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

        // 桌面端備援：當 reqwest 因 rustls 指紋遭 429 或回傳異常時，改用系統 curl（OpenSSL / Schannel）重試
        #[cfg(desktop)]
        if need_curl_fallback {
            match fetch_via_curl(target, cand.use_ssr_headers, cookie_str, proxy_url).await {
                Some((curl_status, curl_html)) => {
                    if curl_status == 429 {
                        saw_rate_limit = true;
                        logger.log_diagnostic(
                            "THREADS",
                            &format!(
                                "curl RATE_LIMITED target={target} ssr={} status=429 len={}",
                                cand.use_ssr_headers,
                                curl_html.len()
                            ),
                        );
                        diagnostics.push(format!("curl(429, len={})", curl_html.len()));
                        if !is_embed && !cand.use_ssr_headers {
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
                                    "curl SUCCESS target={target} ssr={} status={curl_status} len={} formats={} playlist={}",
                                    cand.use_ssr_headers,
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
                        if !is_embed && !cand.use_ssr_headers {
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
            if !is_embed && !cand.use_ssr_headers {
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
    let og_image = extract_meta_content(html, "og:image")
        .or_else(|| extract_video_poster_url(html))
        .or_else(|| extract_content_img_fallback(html));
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
            if unescaped.contains("rsrc.php") {
                continue;
            }
            if seen.insert(unescaped.clone()) {
                urls.push(unescaped);
            }
        }
    }
    urls
}

/// 從 `<video poster="...">` 屬性擷取封面圖網址（排除 `rsrc.php` 佔位圖）。
fn extract_video_poster_url(html: &str) -> Option<String> {
    let re = Regex::new(r#"(?i)<video[^>]+poster=["'](https?://[^"']+)["']"#).ok()?;
    for cap in re.captures_iter(html) {
        if let Some(m) = cap.get(1) {
            let unescaped = unescape_html(m.as_str());
            if !unescaped.contains("rsrc.php") {
                return Some(unescaped);
            }
        }
    }
    None
}

/// 當 `/embed` 頁面缺少 `og:image` 與 `poster` 時，嘗試從非頭像的 `cdninstagram.com` / `fbcdn.net` `<img>` 擷取內容預覽圖。
fn extract_content_img_fallback(html: &str) -> Option<String> {
    let re = Regex::new(r#"(?i)<img[^>]+src=["'](https?://[^"']*(?:cdninstagram\.com|fbcdn\.net)[^"']*)["'][^>]*>"#).ok()?;
    for cap in re.captures_iter(html) {
        let full_tag = cap.get(0).map(|m| m.as_str()).unwrap_or("");
        let src = cap.get(1).map(|m| unescape_html(m.as_str())).unwrap_or_default();
        if src.is_empty()
            || src.contains("rsrc.php")
            || src.contains("s150x150")
            || src.contains("profile_pic")
            || full_tag.contains("width=\"36\"")
            || full_tag.contains("height=\"36\"")
        {
            continue;
        }
        return Some(src);
    }
    None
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
            if unescaped.contains("rsrc.php") {
                continue;
            }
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

/// 精簡的 SSR / 嵌入預覽請求標頭（模擬一般 curl，不帶 Chrome Sec-Fetch 與 Cookie）：
/// 設計目的：Threads `/embed` 與 `/share/` 轉址端點對此標頭會直接回傳輕量 44KB 含 `<video>` 之 HTML，
/// 不會觸發 289KB JS 登入牆或 `HTTP 429`。
fn ssr_embed_headers() -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(USER_AGENT, HeaderValue::from_static("curl/8.5.0"));
    headers.insert(ACCEPT, HeaderValue::from_static("*/*"));
    headers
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

/// 透過系統 `curl` 解析 Threads `/share/...` 短網址之最終轉址目的地。
#[cfg(desktop)]
async fn resolve_redirect_via_curl(url: &str, proxy_url: Option<&str>) -> Option<(u16, String)> {
    #[cfg(target_os = "windows")]
    let null_sink = "NUL";
    #[cfg(not(target_os = "windows"))]
    let null_sink = "/dev/null";

    let mut cmd = tokio::process::Command::new("curl");
    cmd.args([
        "-sSL",
        "--max-time",
        "15",
        "-A",
        "curl/8.5.0",
        "-o",
        null_sink,
        "-w",
        "%{http_code} %{url_effective}",
    ]);
    if let Some(proxy) = proxy_url.map(str::trim).filter(|s| !s.is_empty()) {
        cmd.arg("-x").arg(proxy);
    }
    cmd.arg(url);

    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(0x08000000);
    }

    let out = cmd.output().await.ok()?;
    let raw = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let (code_str, eff_url) = raw.split_once(' ')?;
    let status = code_str.trim().parse::<u16>().ok()?;
    Some((status, eff_url.trim().to_string()))
}

/// 透過系統內建 `curl`（OpenSSL / Schannel）擷取頁面 HTML：
/// 用途：在 `reqwest`（rustls）因 TLS 指紋遭 Meta 邊緣節點回傳 HTTP 429 或異常時作為備援。
#[cfg(desktop)]
async fn fetch_via_curl(
    url: &str,
    use_ssr_headers: bool,
    cookie_header: Option<&str>,
    proxy_url: Option<&str>,
) -> Option<(u16, String)> {
    let mut cmd = tokio::process::Command::new("curl");
    cmd.args(["-sSL", "--max-time", "20"]);
    if use_ssr_headers {
        cmd.args(["-A", "curl/8.5.0", "-H", "Accept: */*"]);
    } else {
        cmd.args([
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
        ]);
    }
    cmd.args(["-w", "\n__OMNI_STATUS__:%{http_code}"]);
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

    #[test]
    fn extracts_ssr_embed_video_and_ignores_rsrc_placeholders() {
        let embed_html = r#"
            <video controls="1" loop="1"><source src="https://scontent-ord5-2.cdninstagram.com/o1/v/clip.mp4?a=1&amp;b=2"/></video>
            <script type="application/json">{"url":"https:\/\/static.cdninstagram.com\/rsrc.php\/y_\/r\/i8Ek3A1myhR.mp4"}</script>
        "#;
        let info = parse_html(embed_html, "https://www.threads.com/@zerotang2/post/DhAszJakYgL", Some("DhAszJakYgL"), Some("zerotang2")).unwrap();
        assert_eq!(info.url, "https://scontent-ord5-2.cdninstagram.com/o1/v/clip.mp4?a=1&b=2");

        let only_rsrc = r#"<script type="application/json">{"url":"https:\/\/static.cdninstagram.com\/rsrc.php\/y_\/r\/i8Ek3A1myhR.mp4"}</script>"#;
        assert!(parse_html(only_rsrc, "https://www.threads.com/@u/post/X", Some("X"), Some("u")).is_none());
    }

    #[tokio::test]
    #[ignore = "requires live internet access to threads.com"]
    async fn live_extracts_threads_share_and_post_urls() {
        let dir = std::env::temp_dir().join(format!("omnifetch_threads_live_{}", uuid::Uuid::new_v4()));
        let logger = DebugLogService::new(&dir);
        logger.set_enabled(true);

        let res1 = extract_threads_media("https://www.threads.com/share/FOPBWGvMi", None, None, &logger).await;
        let _ = std::fs::remove_dir_all(&dir);
        let info = res1.expect("Should extract /share/FOPBWGvMi cleanly");
        assert!(info.url.contains(".mp4"), "Expected mp4 url, got {}", info.url);
    }
}
