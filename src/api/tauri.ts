import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { readText, writeText } from '@tauri-apps/plugin-clipboard-manager';
import { open } from '@tauri-apps/plugin-dialog';
import { openUrl } from '@tauri-apps/plugin-opener';
import type {
  AppErrorCode,
  AppSettings,
  BrowserCookieSyncResult,
  BrowserProfileInfo,
  BrowserSource,
  CookieDomainStats,
  DetectedBrowserInfo,
  DownloadRequest,
  DownloadTask,
  EngineExceptionPayload,
  EngineStatus,
  EngineUpdateResult,
  ImportCookiesResult,
  MediaInfo,
} from '../types';

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

const EMPTY_COOKIE_STATS: CookieDomainStats = {
  total: 0,
  threads: 0,
  instagram: 0,
  youtube: 0,
  xTwitter: 0,
  bilibili: 0,
};

const DEFAULT_FALLBACK_SETTINGS: AppSettings = {
  downloadDir: '~/Downloads/OmniFetch',
  maxConcurrentDownloads: 2,
  concurrentFragments: 4,
  rateLimit: '',
  defaultVideoContainer: 'mp4',
  defaultAudioFormat: 'mp3',
  filenameTemplate: 'title',
  folderOrgMode: 'flat',
  // 預設允許重複下載（skipDuplicates = false），讓使用者可隨時重抓不同畫質或音訊
  skipDuplicates: false,
  authCookieMode: 'none',
  browserSource: 'chrome',
  browserProfile: '',
  cookiesFilePath: '',
  browserCookiesCount: 0,
  autoSyncBrowserCookies: true,
  autoOpenFolderOnComplete: false,
  preferredDownloadMode: 'video',
  preferredAudioStrategy: 'transcode',
  preferredAudioBitrateKbps: 192,
  preferredH264Only: false,
  proxyUrl: '',
  guiStyle: 'proBlue',
  themeMode: 'system',
  localeCode: null,
  enableNotifications: true,
  minimizeToTray: true,
  clipboardAutoDetect: true,
  autoCheckEngineUpdate: true,
  debugMode: false,
};

export function parseEngineError(err: unknown): EngineExceptionPayload {
  if (typeof err === 'object' && err !== null && 'code' in err && 'rawMessage' in err) {
    const obj = err as { code: AppErrorCode; rawMessage: string };
    return { code: obj.code, rawMessage: obj.rawMessage };
  }
  const msg = err instanceof Error ? err.message : String(err);
  return { code: 'unknown', rawMessage: msg };
}

/**
 * 將任意異常值（包含 Tauri EngineError 物件、原生 Error 或字串）轉為可讀的錯誤訊息文字。
 *
 * 用途說明：防止 JS 原生 `String(err)` 將後端回傳的結構化 JSON 錯誤物件顯示為 `[object Object]`。
 * 設計思路：依序讀取 `Error.message`、`rawMessage`、`message`、`error` 欄位，最後安全序列化 JSON。
 * 使用方式：於 `App.tsx` 啟動與設定錯誤提示等 catch 區塊呼叫。
 */
export function formatUnknownError(err: unknown): string {
  if (err instanceof Error) return err.message;
  if (typeof err === 'string') return err;
  if (typeof err === 'object' && err !== null) {
    const record = err as Record<string, unknown>;
    if (typeof record.rawMessage === 'string' && record.rawMessage.trim()) {
      return typeof record.code === 'string'
        ? `[${record.code}] ${record.rawMessage}`
        : record.rawMessage;
    }
    if (typeof record.message === 'string' && record.message.trim()) {
      return record.message;
    }
    if (typeof record.error === 'string' && record.error.trim()) {
      return record.error;
    }
    try {
      return JSON.stringify(err);
    } catch {
      return 'Unknown error';
    }
  }
  return String(err);
}

export const tauriApi = {
  checkEngineStatus: (): Promise<EngineStatus> =>
    isTauriRuntime()
      ? invoke('check_engine_status')
      : Promise.resolve({ ready: true, version: '2026.12.01', hasFfmpeg: true, error: null }),

  setupEngine: (): Promise<EngineStatus> =>
    isTauriRuntime()
      ? invoke('setup_engine_cmd')
      : Promise.resolve({ ready: true, version: '2026.12.01', hasFfmpeg: true, error: null }),

  updateEngine: (currentVersion?: string): Promise<EngineUpdateResult> =>
    isTauriRuntime()
      ? invoke('update_engine_cmd', { currentVersion })
      : Promise.resolve({ updated: false, version: '2026.12.01', message: 'Up to date' }),

  fetchMetadata: (url: string): Promise<MediaInfo> =>
    invoke('fetch_metadata_cmd', { url }),

  enqueueDownloads: (requests: DownloadRequest[]): Promise<DownloadTask[]> =>
    isTauriRuntime() ? invoke('enqueue_downloads', { requests }) : Promise.resolve([]),

  getTasks: (): Promise<DownloadTask[]> =>
    isTauriRuntime() ? invoke('get_tasks') : Promise.resolve([]),

  pauseTask: (taskId: string): Promise<void> =>
    isTauriRuntime() ? invoke('pause_task', { taskId }) : Promise.resolve(),

  resumeTask: (taskId: string): Promise<void> =>
    isTauriRuntime() ? invoke('resume_task', { taskId }) : Promise.resolve(),

  cancelTask: (taskId: string): Promise<void> =>
    isTauriRuntime() ? invoke('cancel_task', { taskId }) : Promise.resolve(),

  removeTask: (taskId: string): Promise<void> =>
    isTauriRuntime() ? invoke('remove_task', { taskId }) : Promise.resolve(),

  clearHistory: (): Promise<void> =>
    isTauriRuntime() ? invoke('clear_history') : Promise.resolve(),

  /** 清除佇列頁面的失敗與已取消項目（保留歷史已完成紀錄） */
  clearFinishedQueue: (): Promise<void> =>
    isTauriRuntime() ? invoke('clear_finished_queue') : Promise.resolve(),

  getSettings: (): Promise<AppSettings> =>
    isTauriRuntime() ? invoke('get_settings') : Promise.resolve(DEFAULT_FALLBACK_SETTINGS),

  saveSettings: (settings: AppSettings): Promise<AppSettings> =>
    isTauriRuntime() ? invoke('save_settings', { settings }) : Promise.resolve(settings),

  /** 偵測本機已安裝瀏覽器與設定檔數量 */
  detectBrowsers: (): Promise<DetectedBrowserInfo[]> =>
    isTauriRuntime()
      ? invoke('detect_browsers')
      : Promise.resolve([
          { source: 'chrome', detected: true, profileCount: 1 },
          { source: 'firefox', detected: true, profileCount: 1 },
        ]),

  /** 列出指定瀏覽器於本機探勘到的所有有效設定檔（Profile）清單 */
  listBrowserProfiles: (browser: BrowserSource): Promise<BrowserProfileInfo[]> =>
    isTauriRuntime() ? invoke('list_browser_profiles', { browser }) : Promise.resolve([]),

  /** 開啟 macOS 系統設定 → 隱私權與安全性 → 完全磁碟取用權限 */
  openMacosPrivacySettings: (): Promise<void> =>
    isTauriRuntime() ? invoke('open_macos_privacy_settings') : Promise.resolve(),

  /** 取得目前認證設定下各平臺有效 Cookie 筆數統計 */
  getCookieDomainStats: (): Promise<CookieDomainStats> =>
    isTauriRuntime() ? invoke('get_cookie_domain_stats') : Promise.resolve(EMPTY_COOKIE_STATS),

  /** 自動掃描 Downloads 資料夾尋找最新的 cookies.txt 路徑 */
  scanDownloadsCookiesTxt: (): Promise<string | null> =>
    isTauriRuntime() ? invoke('scan_downloads_cookies_txt') : Promise.resolve(null),

  /** 解析指定路徑的 cookies.txt 檔案並回傳各平臺分佈統計 */
  analyzeCookiesFile: (path: string): Promise<CookieDomainStats> =>
    isTauriRuntime() ? invoke('analyze_cookies_file', { path }) : Promise.resolve(EMPTY_COOKIE_STATS),

  /** 貼上 Cookie 文字（Netscape cookies.txt 或原始 Cookie Header）並寫入 App 專屬認證檔 */
  importCookiesText: (text: string, defaultDomain: string): Promise<ImportCookiesResult> =>
    isTauriRuntime()
      ? invoke('import_cookies_text', { text, defaultDomain })
      : Promise.resolve({
          path: '/tmp/imported_cookies.txt',
          stats: { ...EMPTY_COOKIE_STATS, total: 1, threads: 1 },
        }),

  syncBrowserCookies: (
    browser: BrowserSource,
    profilePath?: string
  ): Promise<BrowserCookieSyncResult> =>
    invoke('sync_browser_cookies', { browser, profilePath: profilePath || null }),

  clearLoginCookies: (): Promise<void> =>
    isTauriRuntime() ? invoke('clear_login_cookies') : Promise.resolve(),

  getDebugLogPath: (): Promise<string> =>
    isTauriRuntime() ? invoke('get_debug_log_path') : Promise.resolve('omnifetch_debug.log'),

  readDebugLogs: (): Promise<string> =>
    isTauriRuntime() ? invoke('read_debug_logs') : Promise.resolve(''),

  exportDebugLogs: (targetDir: string): Promise<string | null> =>
    isTauriRuntime() ? invoke('export_debug_logs', { targetDir }) : Promise.resolve(null),

  clearDebugLogs: (): Promise<void> =>
    isTauriRuntime() ? invoke('clear_debug_logs') : Promise.resolve(),

  openLocalPath: (path: string): Promise<void> =>
    isTauriRuntime() ? invoke('open_local_path', { path }) : Promise.resolve(),

  isDesktopPlatform: (): Promise<boolean> =>
    isTauriRuntime() ? invoke('is_desktop_platform') : Promise.resolve(true),

  consumeSharedUrl: (): Promise<string | null> =>
    isTauriRuntime() ? invoke('consume_shared_url') : Promise.resolve(null),

  pickDirectory: async (): Promise<string | null> => {
    if (!isTauriRuntime()) return null;
    const res = await open({ directory: true, multiple: false });
    return typeof res === 'string' ? res : null;
  },

  pickCookiesFile: async (): Promise<string | null> => {
    if (!isTauriRuntime()) return null;
    const res = await open({
      multiple: false,
      filters: [{ name: 'Cookies', extensions: ['txt'] }],
    });
    return typeof res === 'string' ? res : null;
  },

  readClipboardText: async (): Promise<string> => {
    if (isTauriRuntime()) {
      try {
        return (await readText()) ?? '';
      } catch {
        // Fall through
      }
    }
    try {
      return await navigator.clipboard.readText();
    } catch {
      return '';
    }
  },

  writeClipboardText: async (text: string): Promise<void> => {
    if (isTauriRuntime()) {
      try {
        await writeText(text);
        return;
      } catch {
        // Fall through
      }
    }
    await navigator.clipboard.writeText(text);
  },

  /** 使用系統預設瀏覽器開啟外部網址（供登入或參考連結使用） */
  openExternalUrl: async (url: string): Promise<void> => {
    if (isTauriRuntime()) {
      await openUrl(url);
      return;
    }
    window.open(url, '_blank', 'noopener,noreferrer');
  },

  onTasksUpdated: (cb: (tasks: DownloadTask[]) => void): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) return Promise.resolve(() => {});
    return listen<DownloadTask[]>('tasks-updated', (e) => cb(e.payload));
  },

  onSharedUrl: (cb: (url: string) => void): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) return Promise.resolve(() => {});
    return listen<{ url?: string }>('sharedUrl', (e) => {
      if (e.payload?.url) cb(e.payload.url);
    });
  },

  /** 監聽系統匣右鍵「貼上連結並立即下載」觸發事件 */
  onTrayQuickDownload: (cb: () => void): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) return Promise.resolve(() => {});
    return listen('tray-quick-download', () => cb());
  },

  /** 監聽所有佇列任務完成事件（供自動開啟下載資料夾使用） */
  onAllDownloadsCompleted: (cb: () => void): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) return Promise.resolve(() => {});
    return listen('all-downloads-completed', () => cb());
  },

  /** 監聽 Tauri 原生檔案拖放事件（用於視窗拖放匯入 cookies.txt） */
  onDragDropFiles: (cb: (paths: string[]) => void): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) return Promise.resolve(() => {});
    return listen<{ paths?: string[] }>('tauri://drag-drop', (e) => {
      if (Array.isArray(e.payload?.paths) && e.payload.paths.length > 0) {
        cb(e.payload.paths);
      }
    });
  },

  reportMobileProgress: (payload: unknown): Promise<void> =>
    isTauriRuntime() ? invoke('report_mobile_progress', { payload }) : Promise.resolve(),

  onAndroidPluginEvents: async (
    onProgress: (payload: unknown) => void,
    onSharedUrl: (url: string) => void
  ): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) return () => {};
    // 直接監聽由原生 OmniFetchAndroidPlugin 派發的 CustomEvent，
    // 避開 Tauri v2 addPluginListener 因缺少 register_listener ACL 導致進度／完成事件遺失。
    const handleProgress = (event: Event) => {
      const detail = (event as CustomEvent<unknown>).detail;
      if (detail) onProgress(detail);
    };
    const handleSharedUrl = (event: Event) => {
      const detail = (event as CustomEvent<{ url?: string }>).detail;
      if (detail?.url) onSharedUrl(detail.url);
    };
    window.addEventListener('omnifetch-download-progress', handleProgress);
    window.addEventListener('omnifetch-shared-url', handleSharedUrl);
    return () => {
      window.removeEventListener('omnifetch-download-progress', handleProgress);
      window.removeEventListener('omnifetch-shared-url', handleSharedUrl);
    };
  },
};
