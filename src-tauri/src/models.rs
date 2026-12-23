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

/// 介面視覺風格列舉（共 6 種主題色系，排版採 3×2 格狀呈現）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GuiStyle {
    ProBlue,
    Emerald,
    AmberStudio,
    AuroraViolet,
    Monochrome,
    RoseCrimson,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ThemeMode {
    System,
    Light,
    Dark,
}

/// 身分驗證 Cookie 來源模式（移除易受 WebView 風控攔截的內建視窗模式，專注於本機瀏覽器與 cookies.txt）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AuthCookieMode {
    None,
    BrowserSync,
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

/// 預設啟用布林旗標的 serde 反序列化補充函式（供舊版資料庫升級時自動補齊新欄位）。
fn default_true() -> bool {
    true
}

/// 預設下載模式（影片優先），供舊版設定缺少欄位時補齊。
fn default_download_mode() -> DownloadMode {
    DownloadMode::Video
}

/// 預設純音訊處理策略（轉檔以支援自訂位元率），供舊版設定缺少欄位時補齊。
fn default_audio_strategy() -> AudioStrategy {
    AudioStrategy::Transcode
}

/// 預設純音訊目標位元率（192 kbps），供舊版設定缺少欄位時補齊。
fn default_audio_bitrate() -> u16 {
    192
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
    /// 使用者指定的瀏覽器設定檔完整路徑（空字串代表自動依最近使用順序探勘全部設定檔）。
    #[serde(default)]
    pub browser_profile: String,
    pub cookies_file_path: String,
    /// 已快取之瀏覽器 Cookie 筆數（取代舊版內建視窗工作階段計數）。
    #[serde(default)]
    pub browser_cookies_count: usize,
    /// 啟動程式時是否在背景靜默自動重新同步瀏覽器 Cookie。
    #[serde(default = "default_true")]
    pub auto_sync_browser_cookies: bool,
    /// 當所有佇列下載任務全部完成時，是否自動開啟儲存資料夾。
    #[serde(default)]
    pub auto_open_folder_on_complete: bool,
    /// 記憶使用者最後一次選擇的下載模式（影片 / 純音訊）。
    #[serde(default = "default_download_mode")]
    pub preferred_download_mode: DownloadMode,
    /// 記憶使用者最後一次選擇的音訊處理策略（原始串流 / 轉檔）。
    #[serde(default = "default_audio_strategy")]
    pub preferred_audio_strategy: AudioStrategy,
    /// 記憶使用者最後一次選擇的音訊目標位元率（kbps）。
    #[serde(default = "default_audio_bitrate")]
    pub preferred_audio_bitrate_kbps: u16,
    /// 記憶使用者是否偏好優先篩選 H.264 (AVC) 編碼視訊。
    #[serde(default)]
    pub preferred_h264_only: bool,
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

/// 各主流影音與社群平臺的有效 Cookie 筆數分佈統計。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CookieDomainStats {
    pub total: usize,
    pub threads: usize,
    pub instagram: usize,
    pub youtube: usize,
    pub x_twitter: usize,
    pub bilibili: usize,
}

/// 瀏覽器 Cookie 同步結果，回報總筆數、暫存檔路徑、命中的設定檔與各站統計。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserCookieSyncResult {
    pub cookie_count: usize,
    pub session_file_path: String,
    pub used_profile: String,
    pub stats: CookieDomainStats,
}

/// 本機已安裝瀏覽器的自動偵測狀態（供前端設定頁顯示瀏覽器與 Profile 數量）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedBrowserInfo {
    pub source: BrowserSource,
    pub detected: bool,
    pub profile_count: usize,
}

/// 探勘到的單一瀏覽器設定檔（Profile）詳細資訊，供前端顯示與指定同步目標。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserProfileInfo {
    pub id: String,
    pub display_name: String,
    pub browser_channel: String,
    pub profile_path: String,
    pub cookies_db_path: String,
    pub is_last_used: bool,
}

/// 貼上 Cookie 文字匯入後的結果，回傳儲存路徑與各平台有效筆數統計。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportCookiesResult {
    pub path: String,
    pub stats: CookieDomainStats,
}

