use serde_json::Value;
use std::path::PathBuf;

use crate::models::{
    AudioFormat, AudioStrategy, DownloadMode, DownloadRequest, FilenameTemplate, FolderOrgMode,
    FormatOption, MediaInfo, PlaylistEntry, SubtitleTrack,
};

pub const PROGRESS_PREFIX: &str = "OMNI_PROG|";
pub const FINAL_PATH_PREFIX: &str = "OMNI_FILE|";

#[cfg(any(desktop, test))]
#[derive(Debug, Clone)]
pub enum ParsedOutputEvent {
    Progress {
        progress: f64,
        downloaded_bytes: Option<u64>,
        total_bytes: Option<u64>,
        speed_text: Option<String>,
        eta_text: Option<String>,
    },
    PostProcessing {
        raw_log_line: Option<String>,
    },
    Completed {
        output_path: String,
    },
    Log {
        raw_log_line: String,
    },
}

pub fn output_pattern_for(template: FilenameTemplate, org_mode: FolderOrgMode) -> String {
    let base = match template {
        FilenameTemplate::Title => "%(title).120B.%(ext)s",
        FilenameTemplate::UploaderTitle => "%(uploader,channel|Unknown)s - %(title).100B.%(ext)s",
        FilenameTemplate::TitleResolution => "%(title).100B [%(height|audio)s].%(ext)s",
        FilenameTemplate::TitleId => "%(title).120B [%(id)s].%(ext)s",
    };

    match org_mode {
        FolderOrgMode::Flat => base.to_string(),
        FolderOrgMode::ByPlatform => format!("%(extractor_key,extractor|Other)s/{base}"),
        FolderOrgMode::ByPlatformAndUploader => {
            format!("%(extractor_key,extractor|Other)s/%(uploader,channel|Unknown)s/{base}")
        }
    }
}

pub fn build_metadata_args(
    url: &str,
    cookies_file: Option<&str>,
    cookies_from_browser: Option<&str>,
    proxy_url: Option<&str>,
) -> Vec<String> {
    let mut args = vec![
        "--dump-single-json".to_string(),
        "--flat-playlist".to_string(),
        "--no-warnings".to_string(),
        "--no-check-certificates".to_string(),
    ];

    if let Some(cf) = cookies_file.map(str::trim).filter(|s| !s.is_empty()) {
        args.push("--cookies".into());
        args.push(cf.into());
    } else if let Some(browser) = cookies_from_browser.map(str::trim).filter(|s| !s.is_empty()) {
        args.push("--cookies-from-browser".into());
        args.push(browser.into());
    }

    if let Some(proxy) = proxy_url.map(str::trim).filter(|s| !s.is_empty()) {
        args.push("--proxy".into());
        args.push(proxy.into());
    }

    args.push(url.to_string());
    args
}

pub fn build_download_args(
    request: &DownloadRequest,
    ffmpeg_location: Option<&str>,
    archive_file: Option<&str>,
) -> Vec<String> {
    let pattern = output_pattern_for(request.filename_template, request.folder_org_mode);
    let output_template = PathBuf::from(&request.output_dir)
        .join(pattern)
        .to_string_lossy()
        .into_owned();

    let progress_tpl = format!(
        "download:{PROGRESS_PREFIX}%(progress.status)s|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress._speed_str)s|%(progress._eta_str)s"
    );

    let mut args = vec![
        "--newline".into(),
        "--no-playlist".into(),
        "--continue".into(),
        "--part".into(),
        "--no-warnings".into(),
        "--progress-template".into(),
        progress_tpl,
        "--print".into(),
        format!("after_move:{FINAL_PATH_PREFIX}%(filepath)s"),
        "-o".into(),
        output_template,
    ];

    if let Some(ff) = ffmpeg_location.map(str::trim).filter(|s| !s.is_empty()) {
        args.push("--ffmpeg-location".into());
        args.push(ff.into());
    }

    let frags = request.concurrent_fragments.clamp(1, 8);
    if frags > 1 {
        args.push("--concurrent-fragments".into());
        args.push(frags.to_string());
    }

    if let Some(limit) = request.rate_limit.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        args.push("--limit-rate".into());
        args.push(limit.into());
    }

    if request.skip_duplicates {
        if let Some(archive) = archive_file.map(str::trim).filter(|s| !s.is_empty()) {
            args.push("--download-archive".into());
            args.push(archive.into());
        }
    }

    match request.mode {
        DownloadMode::Audio => {
            match request.audio_strategy {
                AudioStrategy::OriginalStream => {
                    let selector = request
                        .audio_format_id
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .unwrap_or("bestaudio/best");
                    args.push("-f".into());
                    args.push(selector.into());
                }
                AudioStrategy::Transcode => {
                    args.push("-x".into());
                    args.push("--audio-format".into());
                    args.push(request.audio_format.as_ext().into());
                    args.push("--audio-quality".into());
                    args.push(if request.audio_format == AudioFormat::Flac {
                        "0".into()
                    } else {
                        format!("{}K", request.audio_bitrate_kbps)
                    });
                }
            }
            if request.embed_thumbnail {
                args.push("--embed-thumbnail".into());
            }
            if request.embed_metadata {
                args.push("--add-metadata".into());
            }
        }
        DownloadMode::Video => {
            let vid = request.format_id.as_deref().map(str::trim).filter(|s| !s.is_empty());
            let aid = request
                .audio_format_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let format_selector = match (vid, aid) {
                (Some(v), Some(a)) => format!("{v}+{a}/best"),
                (Some(v), None) => format!("{v}+bestaudio/best"),
                (None, Some(a)) => format!("bestvideo+{a}/best"),
                (None, None) => "bestvideo+bestaudio/best".to_string(),
            };
            args.push("-f".into());
            args.push(format_selector);
            args.push("--merge-output-format".into());
            args.push(request.video_container.as_ext().into());

            if request.embed_metadata {
                args.push("--add-metadata".into());
            }

            if !request.subtitle_langs.is_empty() {
                args.push("--write-subs".into());
                args.push("--write-auto-subs".into());
                args.push("--sub-langs".into());
                args.push(request.subtitle_langs.join(","));
                args.push("--convert-subs".into());
                args.push("srt".into());
                if request.embed_subtitles {
                    args.push("--embed-subs".into());
                }
            }
        }
    }

    if !request.sponsor_block_categories.is_empty() {
        let cats = request
            .sponsor_block_categories
            .iter()
            .map(|c| c.as_ytdlp_name())
            .collect::<Vec<_>>()
            .join(",");
        args.push("--sponsorblock-remove".into());
        args.push(cats);
    }

    if request.split_chapters {
        args.push("--split-chapters".into());
    }

    let start_trim = request.clip_start.as_deref().map(str::trim).unwrap_or("");
    let end_trim = request.clip_end.as_deref().map(str::trim).unwrap_or("");
    if !start_trim.is_empty() || !end_trim.is_empty() {
        let s = if start_trim.is_empty() { "0:00" } else { start_trim };
        let e = if end_trim.is_empty() { "inf" } else { end_trim };
        args.push("--download-sections".into());
        args.push(format!("*{s}-{e}"));
        args.push("--force-keyframes-at-cuts".into());
    }

    if let Some(cf) = request
        .cookies_file
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        args.push("--cookies".into());
        args.push(cf.into());
    } else if let Some(browser) = request.cookies_from_browser {
        args.push("--cookies-from-browser".into());
        args.push(browser.as_ytdlp_flag().into());
    }

    if let Some(proxy) = request
        .proxy_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        args.push("--proxy".into());
        args.push(proxy.into());
    }

    args.push(request.url.clone());
    args
}

#[cfg(any(desktop, test))]
pub fn parse_output_line(line: &str) -> Option<ParsedOutputEvent> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }

    if let Some(path) = trimmed.strip_prefix(FINAL_PATH_PREFIX) {
        let p = path.trim();
        if !p.is_empty() {
            return Some(ParsedOutputEvent::Completed {
                output_path: p.to_string(),
            });
        }
        return None;
    }

    if let Some(rest) = trimmed.strip_prefix(PROGRESS_PREFIX) {
        let parts: Vec<&str> = rest.split('|').collect();
        if parts.len() < 6 {
            return None;
        }
        let status = parts[0].trim();
        let downloaded = parts[1].trim().parse::<u64>().ok();
        let total = parts[2]
            .trim()
            .parse::<u64>()
            .ok()
            .or_else(|| parts[3].trim().parse::<u64>().ok());
        let speed_text = clean_metric(parts[4]);
        let eta_text = clean_metric(parts[5]);

        if status == "finished" {
            return Some(ParsedOutputEvent::PostProcessing { raw_log_line: None });
        }

        let progress = match (downloaded, total) {
            (Some(d), Some(t)) if t > 0 => (d as f64 / t as f64).clamp(0.0, 0.99),
            _ => 0.0,
        };

        return Some(ParsedOutputEvent::Progress {
            progress,
            downloaded_bytes: downloaded,
            total_bytes: total,
            speed_text,
            eta_text,
        });
    }

    if trimmed.starts_with("[Merger]")
        || trimmed.starts_with("[ExtractAudio]")
        || trimmed.starts_with("[EmbedThumbnail]")
        || trimmed.starts_with("[EmbedSubtitle]")
        || trimmed.starts_with("[SubtitlesConvertor]")
        || trimmed.starts_with("[Metadata]")
        || trimmed.starts_with("[SponsorBlock]")
        || trimmed.starts_with("[SplitChapters]")
    {
        return Some(ParsedOutputEvent::PostProcessing {
            raw_log_line: Some(trimmed.to_string()),
        });
    }

    Some(ParsedOutputEvent::Log {
        raw_log_line: trimmed.to_string(),
    })
}

#[cfg(any(desktop, test))]
fn clean_metric(raw: &str) -> Option<String> {
    let v = raw.trim();
    if v.is_empty() || v == "NA" || v == "Unknown" {
        None
    } else {
        Some(v.to_string())
    }
}

pub fn parse_media_info_json(raw_json: &str, fallback_url: &str) -> Result<MediaInfo, String> {
    let root: Value = serde_json::from_str(raw_json).map_err(|e| e.to_string())?;
    let obj = root.as_object().ok_or("Expected JSON object")?;

    let is_playlist = obj
        .get("_type")
        .and_then(Value::as_str)
        .map(|t| t == "playlist")
        .unwrap_or(false)
        || obj.get("entries").and_then(Value::as_array).is_some();

    let id = obj
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("unknown")
        .to_string();
    let title = obj
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("Untitled")
        .to_string();
    let uploader = obj
        .get("uploader")
        .or_else(|| obj.get("channel"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let extractor = obj
        .get("extractor_key")
        .or_else(|| obj.get("extractor"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let duration_secs = obj.get("duration").and_then(Value::as_f64).map(|d| d as u64);
    let thumbnail_url = obj
        .get("thumbnail")
        .and_then(Value::as_str)
        .map(str::to_string);
    let webpage_url = obj
        .get("webpage_url")
        .and_then(Value::as_str)
        .unwrap_or(fallback_url)
        .to_string();

    if is_playlist {
        let mut entries = Vec::new();
        if let Some(arr) = obj.get("entries").and_then(Value::as_array) {
            for item in arr {
                let entry_id = item
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let entry_url = item
                    .get("url")
                    .or_else(|| item.get("webpage_url"))
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .unwrap_or_else(|| {
                        if !entry_id.is_empty() && extractor.as_deref() == Some("Youtube") {
                            format!("https://www.youtube.com/watch?v={entry_id}")
                        } else {
                            webpage_url.clone()
                        }
                    });
                entries.push(PlaylistEntry {
                    id: if entry_id.is_empty() {
                        entry_url.clone()
                    } else {
                        entry_id
                    },
                    url: entry_url,
                    title: item
                        .get("title")
                        .and_then(Value::as_str)
                        .unwrap_or("Untitled")
                        .to_string(),
                    uploader: item
                        .get("uploader")
                        .or_else(|| item.get("channel"))
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    duration_secs: item
                        .get("duration")
                        .and_then(Value::as_f64)
                        .map(|d| d as u64),
                    thumbnail_url: item
                        .get("thumbnail")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                });
            }
        }
        return Ok(MediaInfo {
            id,
            url: webpage_url,
            title,
            uploader,
            extractor,
            duration_secs,
            thumbnail_url,
            is_playlist: true,
            entries,
            video_formats: vec![],
            audio_formats: vec![],
            subtitles: vec![],
        });
    }

    let mut video_formats = Vec::new();
    let mut audio_formats = Vec::new();

    if let Some(formats) = obj.get("formats").and_then(Value::as_array) {
        for f in formats {
            let Some(fmt_id) = f.get("format_id").and_then(Value::as_str) else {
                continue;
            };
            let ext = f
                .get("ext")
                .and_then(Value::as_str)
                .unwrap_or("mp4")
                .to_string();
            let vcodec = f
                .get("vcodec")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|v| !v.is_empty() && *v != "none")
                .map(str::to_string);
            let acodec = f
                .get("acodec")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|a| !a.is_empty() && *a != "none")
                .map(str::to_string);

            if vcodec.is_none() && acodec.is_none() {
                continue;
            }

            let width = f.get("width").and_then(Value::as_u64).map(|v| v as u32);
            let height = f.get("height").and_then(Value::as_u64).map(|v| v as u32);
            let fps = f.get("fps").and_then(Value::as_f64);
            let tbr_kbps = f.get("tbr").and_then(Value::as_f64);
            let abr_kbps = f.get("abr").and_then(Value::as_f64);
            let filesize_bytes = f
                .get("filesize")
                .or_else(|| f.get("filesize_approx"))
                .and_then(Value::as_u64);
            let direct_url = f.get("url").and_then(Value::as_str).map(str::to_string);

            let is_audio_only = vcodec.is_none() && acodec.is_some();
            let is_video_only = vcodec.is_some() && acodec.is_none();

            let resolution = if is_audio_only {
                abr_kbps
                    .map(|a| format!("{} kbps", a.round() as u32))
                    .unwrap_or_else(|| "Audio".into())
            } else {
                height
                    .map(|h| format!("{h}p"))
                    .or_else(|| {
                        f.get("resolution")
                            .and_then(Value::as_str)
                            .map(str::to_string)
                    })
                    .unwrap_or_else(|| "Video".into())
            };

            let opt = FormatOption {
                format_id: fmt_id.to_string(),
                ext,
                resolution,
                width,
                height,
                fps,
                vcodec,
                acodec,
                tbr_kbps,
                abr_kbps,
                filesize_bytes,
                is_audio_only,
                is_video_only,
                direct_url,
            };

            if is_audio_only {
                audio_formats.push(opt);
            } else {
                video_formats.push(opt);
            }
        }
    }

    video_formats.sort_by(|a, b| {
        let h_cmp = b.height.unwrap_or(0).cmp(&a.height.unwrap_or(0));
        if h_cmp != std::cmp::Ordering::Equal {
            return h_cmp;
        }
        b.tbr_kbps
            .unwrap_or(0.0)
            .partial_cmp(&a.tbr_kbps.unwrap_or(0.0))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    audio_formats.sort_by(|a, b| {
        b.abr_kbps
            .unwrap_or(0.0)
            .partial_cmp(&a.abr_kbps.unwrap_or(0.0))
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let mut subtitles = Vec::new();
    for (field, is_auto) in [("subtitles", false), ("automatic_captions", true)] {
        if let Some(map) = obj.get(field).and_then(Value::as_object) {
            for (lang, tracks) in map {
                if subtitles.iter().any(|s: &SubtitleTrack| s.lang == *lang) {
                    continue;
                }
                let name = tracks
                    .as_array()
                    .and_then(|arr| arr.first())
                    .and_then(|t| t.get("name"))
                    .and_then(Value::as_str)
                    .unwrap_or(lang)
                    .to_string();
                subtitles.push(SubtitleTrack {
                    lang: lang.clone(),
                    name,
                    is_auto,
                });
            }
        }
    }

    Ok(MediaInfo {
        id,
        url: webpage_url,
        title,
        uploader,
        extractor,
        duration_secs,
        thumbnail_url,
        is_playlist: false,
        entries: vec![],
        video_formats,
        audio_formats,
        subtitles,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{BrowserSource, SponsorBlockCategory, VideoContainer};

    fn sample_request() -> DownloadRequest {
        DownloadRequest {
            url: "https://www.youtube.com/watch?v=123".into(),
            title: "Sample".into(),
            thumbnail_url: None,
            mode: DownloadMode::Video,
            output_dir: "/downloads".into(),
            format_id: Some("137".into()),
            audio_format_id: Some("140".into()),
            audio_strategy: AudioStrategy::Transcode,
            audio_bitrate_kbps: 192,
            video_container: VideoContainer::Mp4,
            audio_format: AudioFormat::Mp3,
            embed_thumbnail: true,
            embed_metadata: true,
            subtitle_langs: vec!["zh-Hant".into()],
            embed_subtitles: true,
            clip_start: Some("0:10".into()),
            clip_end: Some("0:45".into()),
            filename_template: FilenameTemplate::Title,
            folder_org_mode: FolderOrgMode::ByPlatform,
            concurrent_fragments: 4,
            rate_limit: Some("5M".into()),
            skip_duplicates: true,
            sponsor_block_categories: vec![
                SponsorBlockCategory::Sponsor,
                SponsorBlockCategory::Intro,
            ],
            split_chapters: true,
            cookies_file: None,
            cookies_from_browser: Some(BrowserSource::Chrome),
            proxy_url: None,
        }
    }

    #[test]
    fn builds_full_ytdlp_args_with_power_features() {
        let req = sample_request();
        let args = build_download_args(&req, Some("/usr/bin"), Some("/tmp/archive.txt"));
        assert!(args.windows(2).any(|w| w == ["--concurrent-fragments", "4"]));
        assert!(args.windows(2).any(|w| w == ["--limit-rate", "5M"]));
        assert!(args.windows(2).any(|w| w == ["--download-archive", "/tmp/archive.txt"]));
        assert!(args.windows(2).any(|w| w == ["--sponsorblock-remove", "sponsor,intro"]));
        assert!(args.contains(&"--split-chapters".to_string()));
        assert!(args.windows(2).any(|w| w == ["--cookies-from-browser", "chrome"]));
        assert!(args.iter().any(|a| a.contains("%(extractor_key,extractor|Other)s")));
    }

    #[test]
    fn parses_progress_and_final_path() {
        let p = parse_output_line("OMNI_PROG|downloading|524288|1048576|NA|2.5MiB/s|00:05");
        assert!(matches!(p, Some(ParsedOutputEvent::Progress { progress, .. }) if (progress - 0.5).abs() < 0.01));

        let done = parse_output_line("OMNI_FILE|/tmp/video.mp4");
        assert!(matches!(done, Some(ParsedOutputEvent::Completed { output_path }) if output_path == "/tmp/video.mp4"));
    }
}
