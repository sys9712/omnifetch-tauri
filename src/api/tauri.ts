import { addPluginListener, invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { readText, writeText } from '@tauri-apps/plugin-clipboard-manager';
import { open } from '@tauri-apps/plugin-dialog';
import { openUrl } from '@tauri-apps/plugin-opener';
import type {
  AppErrorCode,
  AppSettings,
  BrowserSource,
  DownloadRequest,
  DownloadTask,
  EngineExceptionPayload,
  EngineStatus,
  EngineUpdateResult,
  LoginSessionSyncResult,
  MediaInfo,
} from '../types';

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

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
  cookiesFilePath: '',
  sessionCookiesCount: 0,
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

  getSettings: (): Promise<AppSettings> =>
    isTauriRuntime() ? invoke('get_settings') : Promise.resolve(DEFAULT_FALLBACK_SETTINGS),

  saveSettings: (settings: AppSettings): Promise<AppSettings> =>
    isTauriRuntime() ? invoke('save_settings', { settings }) : Promise.resolve(settings),

  openLoginWindow: (loginUrl: string): Promise<LoginSessionSyncResult | null> =>
    isTauriRuntime() ? invoke('open_login_window', { loginUrl }) : Promise.resolve(null),

  syncLoginWindowCookies: (loginUrl: string): Promise<LoginSessionSyncResult> =>
    invoke('sync_login_window_cookies', { loginUrl }),

  syncBrowserCookies: (browser: BrowserSource): Promise<LoginSessionSyncResult> =>
    invoke('sync_browser_cookies', { browser }),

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

  reportMobileProgress: (payload: unknown): Promise<void> =>
    isTauriRuntime() ? invoke('report_mobile_progress', { payload }) : Promise.resolve(),

  onAndroidPluginEvents: async (
    onProgress: (payload: unknown) => void,
    onSharedUrl: (url: string) => void
  ): Promise<UnlistenFn> => {
    if (!isTauriRuntime()) return () => {};
    try {
      const l1 = await addPluginListener('omnifetch-android', 'downloadProgress', onProgress);
      const l2 = await addPluginListener<{ url?: string }>(
        'omnifetch-android',
        'sharedUrl',
        (payload) => {
          if (payload?.url) onSharedUrl(payload.url);
        }
      );
      return () => {
        void l1.unregister();
        void l2.unregister();
      };
    } catch {
      return () => {};
    }
  },
};
