use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AppErrorCode {
    InvalidUrl,
    LoginRequired,
    GeoBlocked,
    Unavailable,
    DrmProtected,
    ExtractorOutdated,
    Network,
    RateLimited,
    BinaryMissing,
    Unknown,
}

#[derive(Debug, Error, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[error("{code:?}: {raw_message}")]
pub struct EngineError {
    pub code: AppErrorCode,
    pub raw_message: String,
}

impl EngineError {
    pub fn new(code: AppErrorCode, msg: impl Into<String>) -> Self {
        Self {
            code,
            raw_message: msg.into(),
        }
    }
}

pub fn classify_error(raw: &str) -> AppErrorCode {
    let lower = raw.to_lowercase();

    // 若網址被截斷或影片 ID 不完整，歸類為 InvalidUrl 以便給予清楚提示
    if lower.contains("truncated_id")
        || lower.contains("incomplete youtube id")
        || lower.contains("looks truncated")
        || lower.contains("not a valid url")
    {
        return AppErrorCode::InvalidUrl;
    }

    if lower.contains("drm")
        || lower.contains("widevine")
        || lower.contains("fairplay")
        || lower.contains("playready")
        || lower.contains("this video is drm protected")
    {
        return AppErrorCode::DrmProtected;
    }

    if lower.contains("http error 429")
        || lower.contains("status=429")
        || lower.contains("too many requests")
        || lower.contains("rate limit")
        || lower.contains("rate-limit")
    {
        return AppErrorCode::RateLimited;
    }

    if lower.contains("sign in to confirm")
        || lower.contains("confirm your age")
        || lower.contains("login required")
        || lower.contains("cookies-from-browser")
        || lower.contains("members-only")
        || lower.contains("requires authentication")
        || lower.contains("not a bot")
    {
        return AppErrorCode::LoginRequired;
    }

    if lower.contains("not available in your country")
        || lower.contains("not made this video available in your country")
        || lower.contains("geo-restricted")
        || lower.contains("geo restricted")
        || lower.contains("blocked it in your country")
    {
        return AppErrorCode::GeoBlocked;
    }

    if lower.contains("private video")
        || lower.contains("video unavailable")
        || lower.contains("has been removed")
        || lower.contains("account associated with this video has been terminated")
        || lower.contains("http error 404")
        || lower.contains("unsupported url")
    {
        return AppErrorCode::Unavailable;
    }

    if lower.contains("unable to extract")
        || lower.contains("signature extraction failed")
        || lower.contains("nsig extraction failed")
        || lower.contains("http error 403")
    {
        return AppErrorCode::ExtractorOutdated;
    }

    if lower.contains("no such file or directory")
        || lower.contains("binary not found")
        || lower.contains("ffmpeg not found")
        || lower.contains("yt-dlp not found")
    {
        return AppErrorCode::BinaryMissing;
    }

    if lower.contains("timed out")
        || lower.contains("connection reset")
        || lower.contains("connection refused")
        || lower.contains("failed to resolve")
        || lower.contains("unable to download webpage")
        || lower.contains("network is unreachable")
        || lower.contains("temporary failure in name resolution")
    {
        return AppErrorCode::Network;
    }

    AppErrorCode::Unknown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_rate_limit_before_generic_network_error() {
        assert_eq!(
            classify_error(
                "ERROR: [generic] Unable to download webpage: HTTP Error 429: Too Many Requests"
            ),
            AppErrorCode::RateLimited
        );
    }

    #[test]
    fn classifies_geo_block_and_login_errors() {
        assert_eq!(
            classify_error("ERROR: The uploader has not made this video available in your country"),
            AppErrorCode::GeoBlocked
        );
        assert_eq!(
            classify_error("ERROR: Sign in to confirm you're not a bot"),
            AppErrorCode::LoginRequired
        );
        assert_eq!(
            classify_error("ERROR: This video is DRM protected"),
            AppErrorCode::DrmProtected
        );
    }
}
