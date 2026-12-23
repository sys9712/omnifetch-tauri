export type DownloadMode = 'video' | 'audio';
export type AudioStrategy = 'originalStream' | 'transcode';
export type VideoContainer = 'mp4' | 'mkv' | 'webm';
export type AudioFormat = 'mp3' | 'm4a' | 'flac' | 'opus' | 'wav';
export type FilenameTemplate = 'title' | 'uploaderTitle' | 'titleResolution' | 'titleId';
export type GuiStyle =
  | 'proBlue'
  | 'emerald'
  | 'amberStudio'
  | 'auroraViolet'
  | 'monochrome'
  | 'roseCrimson';
export type ThemeMode = 'system' | 'light' | 'dark';
export type AuthCookieMode = 'none' | 'browserSync' | 'cookiesFile';
export type BrowserSource = 'chrome' | 'edge' | 'firefox' | 'brave' | 'safari' | 'chromium';
export type FolderOrgMode = 'flat' | 'byPlatform' | 'byPlatformAndUploader';
export type SponsorBlockCategory = 'sponsor' | 'intro' | 'outro' | 'selfPromo' | 'interaction';

export type DownloadStatus =
  | 'queued'
  | 'fetching'
  | 'downloading'
  | 'postProcessing'
  | 'paused'
  | 'completed'
  | 'failed'
  | 'canceled';

export type AppErrorCode =
  | 'invalidUrl'
  | 'loginRequired'
  | 'geoBlocked'
  | 'unavailable'
  | 'drmProtected'
  | 'extractorOutdated'
  | 'network'
  | 'rateLimited'
  | 'binaryMissing'
  | 'unknown';

export interface FormatOption {
  formatId: string;
  ext: string;
  resolution: string;
  width?: number | null;
  height?: number | null;
  fps?: number | null;
  vcodec?: string | null;
  acodec?: string | null;
  tbrKbps?: number | null;
  abrKbps?: number | null;
  filesizeBytes?: number | null;
  isAudioOnly: boolean;
  isVideoOnly: boolean;
  directUrl?: string | null;
}

export interface SubtitleTrack {
  lang: string;
  name: string;
  isAuto: boolean;
}

export interface PlaylistEntry {
  id: string;
  url: string;
  title: string;
  uploader?: string | null;
  durationSecs?: number | null;
  thumbnailUrl?: string | null;
}

export interface MediaInfo {
  id: string;
  url: string;
  title: string;
  uploader?: string | null;
  extractor?: string | null;
  durationSecs?: number | null;
  thumbnailUrl?: string | null;
  isPlaylist: boolean;
  entries: PlaylistEntry[];
  videoFormats: FormatOption[];
  audioFormats: FormatOption[];
  subtitles: SubtitleTrack[];
}

export interface DownloadRequest {
  url: string;
  title: string;
  thumbnailUrl?: string | null;
  mode: DownloadMode;
  outputDir: string;
  formatId?: string | null;
  audioFormatId?: string | null;
  audioStrategy: AudioStrategy;
  audioBitrateKbps: number;
  videoContainer: VideoContainer;
  audioFormat: AudioFormat;
  embedThumbnail: boolean;
  embedMetadata: boolean;
  subtitleLangs: string[];
  embedSubtitles: boolean;
  clipStart?: string | null;
  clipEnd?: string | null;
  filenameTemplate: FilenameTemplate;
  folderOrgMode: FolderOrgMode;
  concurrentFragments: number;
  rateLimit?: string | null;
  skipDuplicates: boolean;
  sponsorBlockCategories: SponsorBlockCategory[];
  splitChapters: boolean;
  cookiesFile?: string | null;
  cookiesFromBrowser?: BrowserSource | null;
  proxyUrl?: string | null;
}

export interface DownloadTask {
  id: string;
  request: DownloadRequest;
  status: DownloadStatus;
  progress: number;
  downloadedBytes?: number | null;
  totalBytes?: number | null;
  speedText?: string | null;
  etaText?: string | null;
  outputPath?: string | null;
  errorCode?: AppErrorCode | null;
  errorDetail?: string | null;
  logs: string[];
  createdAt: number;
  updatedAt: number;
}

export interface AppSettings {
  downloadDir: string;
  maxConcurrentDownloads: number;
  concurrentFragments: number;
  rateLimit: string;
  defaultVideoContainer: VideoContainer;
  defaultAudioFormat: AudioFormat;
  filenameTemplate: FilenameTemplate;
  folderOrgMode: FolderOrgMode;
  skipDuplicates: boolean;
  authCookieMode: AuthCookieMode;
  browserSource: BrowserSource;
  /** 使用者指定之瀏覽器設定檔路徑（空字串代表自動依最近使用順序嘗試） */
  browserProfile: string;
  cookiesFilePath: string;
  browserCookiesCount: number;
  autoSyncBrowserCookies: boolean;
  autoOpenFolderOnComplete: boolean;
  preferredDownloadMode: DownloadMode;
  preferredAudioStrategy: AudioStrategy;
  preferredAudioBitrateKbps: number;
  preferredH264Only: boolean;
  proxyUrl: string;
  guiStyle: GuiStyle;
  themeMode: ThemeMode;
  localeCode: string | null;
  enableNotifications: boolean;
  minimizeToTray: boolean;
  clipboardAutoDetect: boolean;
  autoCheckEngineUpdate: boolean;
  debugMode: boolean;
}

export interface EngineStatus {
  ready: boolean;
  version: string;
  hasFfmpeg: boolean;
  error?: string | null;
}

export interface EngineUpdateResult {
  updated: boolean;
  version: string;
  message: string;
}

/** 各影音社群平臺的有效 Cookie 筆數分佈統計 */
export interface CookieDomainStats {
  total: number;
  threads: number;
  instagram: number;
  youtube: number;
  xTwitter: number;
  bilibili: number;
}

/** 本機瀏覽器 Cookie 同步結果 */
export interface BrowserCookieSyncResult {
  cookieCount: number;
  sessionFilePath: string;
  usedProfile: string;
  stats: CookieDomainStats;
}

/** 本機已安裝瀏覽器與設定檔數量偵測資訊 */
export interface DetectedBrowserInfo {
  source: BrowserSource;
  detected: boolean;
  profileCount: number;
}

/** 探勘到的單一瀏覽器設定檔詳細資訊 */
export interface BrowserProfileInfo {
  id: string;
  displayName: string;
  browserChannel: string;
  profilePath: string;
  cookiesDbPath: string;
  isLastUsed: boolean;
}

export interface EngineExceptionPayload {
  code: AppErrorCode;
  rawMessage: string;
}

/** 貼上 Cookie 文字匯入結果 */
export interface ImportCookiesResult {
  path: string;
  stats: CookieDomainStats;
}

