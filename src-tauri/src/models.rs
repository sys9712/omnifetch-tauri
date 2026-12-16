use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DownloadMode {
    Video,
    Audio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AudioStrategy {
    OriginalStream,
    Transcode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VideoContainer {
    Mp4,
    Mkv,
    Webm,
}

impl VideoContainer {
    pub fn as_ext(&self) -> &'static str {
        match self {
            Self::Mp4 => "mp4",
            Self::Mkv => "mkv",
            Self::Webm => "webm",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AudioFormat {
    Mp3,
    M4a,
    Flac,
    Opus,
    Wav,
}

impl AudioFormat {
    pub fn as_ext(&self) -> &'static str {
        match self {
            Self::Mp3 => "mp3",
            Self::M4a => "m4a",
            Self::Flac => "flac",
            Self::Opus => "opus",
            Self::Wav => "wav",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FilenameTemplate {
    Title,
    UploaderTitle,
    TitleResolution,
    TitleId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GuiStyle {
    ProBlue,
    Emerald,
    AmberStudio,
    AuroraViolet,
    Monochrome,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ThemeMode {
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AuthCookieMode {
    None,
    BrowserSync,
    InAppWebView,
    CookiesFile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BrowserSource {
    Chrome,
    Edge,
    Firefox,
    Brave,
    Safari,
    Chromium,
}

impl BrowserSource {
    pub fn as_ytdlp_flag(&self) -> &'static str {
        match self {
            Self::Chrome => "chrome",
            Self::Edge => "edge",
            Self::Firefox => "firefox",
            Self::Brave => "brave",
            Self::Safari => "safari",
            Self::Chromium => "chromium",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FolderOrgMode {
    Flat,
    ByPlatform,
    ByPlatformAndUploader,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SponsorBlockCategory {
    Sponsor,
    Intro,
    Outro,
    SelfPromo,
    Interaction,
}

impl SponsorBlockCategory {
    pub fn as_ytdlp_name(&self) -> &'static str {
        match self {
            Self::Sponsor => "sponsor",
            Self::Intro => "intro",
            Self::Outro => "outro",
            Self::SelfPromo => "selfpromo",
            Self::Interaction => "interaction",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormatOption {
    pub format_id: String,
    pub ext: String,
    pub resolution: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<f64>,
    pub vcodec: Option<String>,
    pub acodec: Option<String>,
    pub tbr_kbps: Option<f64>,
    pub abr_kbps: Option<f64>,
    pub filesize_bytes: Option<u64>,
    pub is_audio_only: bool,
    pub is_video_only: bool,
    pub direct_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubtitleTrack {
    pub lang: String,
    pub name: String,
    pub is_auto: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistEntry {
    pub id: String,
    pub url: String,
    pub title: String,
    pub uploader: Option<String>,
    pub duration_secs: Option<u64>,
    pub thumbnail_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaInfo {
    pub id: String,
    pub url: String,
    pub title: String,
    pub uploader: Option<String>,
    pub extractor: Option<String>,
    pub duration_secs: Option<u64>,
    pub thumbnail_url: Option<String>,
    pub is_playlist: bool,
    pub entries: Vec<PlaylistEntry>,
    pub video_formats: Vec<FormatOption>,
    pub audio_formats: Vec<FormatOption>,
    pub subtitles: Vec<SubtitleTrack>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadRequest {
    pub url: String,
    pub title: String,
    pub thumbnail_url: Option<String>,
    pub mode: DownloadMode,
    pub output_dir: String,
    pub format_id: Option<String>,
    pub audio_format_id: Option<String>,
    pub audio_strategy: AudioStrategy,
    pub audio_bitrate_kbps: u32,
    pub video_container: VideoContainer,
    pub audio_format: AudioFormat,
    pub embed_thumbnail: bool,
    pub embed_metadata: bool,
    pub subtitle_langs: Vec<String>,
    pub embed_subtitles: bool,
    pub clip_start: Option<String>,
    pub clip_end: Option<String>,
    pub filename_template: FilenameTemplate,
    pub folder_org_mode: FolderOrgMode,
    pub concurrent_fragments: u8,
    pub rate_limit: Option<String>,
    pub skip_duplicates: bool,
    pub sponsor_block_categories: Vec<SponsorBlockCategory>,
    pub split_chapters: bool,
    pub cookies_file: Option<String>,
    pub cookies_from_browser: Option<BrowserSource>,
    pub proxy_url: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DownloadStatus {
    Queued,
    Fetching,
    Downloading,
    PostProcessing,
    Paused,
    Completed,
    Failed,
    Canceled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadTask {
    pub id: String,
    pub request: DownloadRequest,
    pub status: DownloadStatus,
    pub progress: f64,
    pub downloaded_bytes: Option<u64>,
    pub total_bytes: Option<u64>,
    pub speed_text: Option<String>,
    pub eta_text: Option<String>,
    pub output_path: Option<String>,
    pub error_code: Option<crate::error_mapper::AppErrorCode>,
    pub error_detail: Option<String>,
    pub logs: Vec<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub download_dir: String,
    pub max_concurrent_downloads: u8,
    pub concurrent_fragments: u8,
    pub rate_limit: String,
    pub default_video_container: VideoContainer,
    pub default_audio_format: AudioFormat,
    pub filename_template: FilenameTemplate,
    pub folder_org_mode: FolderOrgMode,
    pub skip_duplicates: bool,
    pub auth_cookie_mode: AuthCookieMode,
    pub browser_source: BrowserSource,
    pub cookies_file_path: String,
    pub session_cookies_count: usize,
    pub proxy_url: String,
    pub gui_style: GuiStyle,
    pub theme_mode: ThemeMode,
    pub locale_code: Option<String>,
    pub enable_notifications: bool,
    pub minimize_to_tray: bool,
    pub clipboard_auto_detect: bool,
    pub auto_check_engine_update: bool,
    pub debug_mode: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineStatus {
    pub ready: bool,
    pub version: String,
    pub has_ffmpeg: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineUpdateResult {
    pub updated: bool,
    pub version: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginSessionSyncResult {
    pub cookie_count: usize,
    pub session_file_path: String,
}
