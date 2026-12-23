import { useEffect, useState } from 'react';
import {
  Bell,
  Bug,
  CheckCircle2,
  ClipboardCheck,
  Cookie,
  Copy,
  Cpu,
  ExternalLink,
  Folder,
  FolderSearch,
  FolderTree,
  Gauge,
  Globe,
  Info,
  KeyRound,
  Palette,
  RefreshCw,
  Save,
  Shield,
  SlidersHorizontal,
  Trash2,
  Upload,
} from 'lucide-react';
import { tauriApi } from '../api/tauri';
import { OmniCard } from '../components/OmniCard';
import { useI18n } from '../i18n';
import { GUI_STYLE_TOKENS } from '../theme/guiStyles';
import type {
  AppSettings,
  AudioFormat,
  AuthCookieMode,
  BrowserProfileInfo,
  BrowserSource,
  CookieDomainStats,
  DetectedBrowserInfo,
  FilenameTemplate,
  FolderOrgMode,
  GuiStyle,
  ThemeMode,
  VideoContainer,
} from '../types';

interface SettingsPageProps {
  settings: AppSettings;
  engineVersion: string;
  isDesktop: boolean;
  onUpdateSettings: (next: AppSettings) => Promise<void>;
  onEngineVersionUpdated: (version: string) => void;
  onToast: (msg: string) => void;
}

const LOGIN_PRESETS = [
  { label: 'Threads', url: 'https://www.threads.com/login' },
  { label: 'Instagram', url: 'https://www.instagram.com/accounts/login/' },
  { label: 'YouTube', url: 'https://accounts.google.com/' },
  { label: 'X / Twitter', url: 'https://x.com/i/flow/login' },
  { label: 'Bilibili', url: 'https://passport.bilibili.com/login' },
];

const COOKIE_DOMAIN_PRESETS = [
  { label: 'Threads (threads.com / .net)', value: 'threads.com' },
  { label: 'Instagram', value: 'instagram.com' },
  { label: 'YouTube', value: 'youtube.com' },
  { label: 'X / Twitter', value: 'x.com' },
  { label: 'Bilibili', value: 'bilibili.com' },
];

/**
 * 各平臺有效 Cookie 筆數分佈徽章列：
 * 協助使用者在同步瀏覽器或匯入 cookies.txt 後，直觀確認目標網站是否已有憑證。
 */
function CookieStatsBar({ stats }: { stats: CookieDomainStats }) {
  const items = [
    { label: 'Total', value: stats.total },
    { label: 'Threads', value: stats.threads },
    { label: 'IG', value: stats.instagram },
    { label: 'YouTube', value: stats.youtube },
    { label: 'X', value: stats.xTwitter },
    { label: 'Bilibili', value: stats.bilibili },
  ];
  return (
    <div className="flex flex-wrap items-center gap-1.5 rounded-lg border border-emerald-500/30 bg-emerald-500/10 px-2.5 py-2 text-[11px]">
      <CheckCircle2 className="h-3.5 w-3.5 shrink-0 text-emerald-600 dark:text-emerald-400" />
      {items.map((item) => (
        <span
          key={item.label}
          className="rounded-md bg-[var(--omni-surface-solid)] px-2 py-0.5 font-mono font-semibold text-[var(--omni-text)] shadow-2xs"
        >
          {item.label}: {item.value}
        </span>
      ))}
    </div>
  );
}

export function SettingsPage({
  settings,
  engineVersion,
  isDesktop,
  onUpdateSettings,
  onEngineVersionUpdated,
  onToast,
}: SettingsPageProps) {
  const t = useI18n();
  const [updatingEngine, setUpdatingEngine] = useState(false);
  const [syncingAuth, setSyncingAuth] = useState(false);
  const [detectedBrowsers, setDetectedBrowsers] = useState<DetectedBrowserInfo[]>([]);
  const [browserProfiles, setBrowserProfiles] = useState<BrowserProfileInfo[]>([]);
  const [cookieStats, setCookieStats] = useState<CookieDomainStats | null>(null);
  const [browserSyncError, setBrowserSyncError] = useState<string | null>(null);
  const [logPath, setLogPath] = useState('');
  const [logModalContent, setLogModalContent] = useState<string | null>(null);
  const [pastePanelOpen, setPastePanelOpen] = useState(!isDesktop);
  const [pasteText, setPasteText] = useState('');
  const [pasteDomain, setPasteDomain] = useState('threads.com');
  const [importingPasted, setImportingPasted] = useState(false);

  useEffect(() => {
    void tauriApi.getDebugLogPath().then(setLogPath);
    if (isDesktop) {
      void tauriApi.detectBrowsers().then(setDetectedBrowsers).catch(() => {});
    } else {
      setPastePanelOpen(true);
    }
    void tauriApi.getCookieDomainStats().then(setCookieStats).catch(() => {});
  }, [isDesktop, settings.authCookieMode, settings.cookiesFilePath]);

  // 切換瀏覽器 Cookie 同步模式或變更來源瀏覽器時，重新探勘該瀏覽器所有可用設定檔
  useEffect(() => {
    if (!isDesktop || settings.authCookieMode !== 'browserSync') {
      setBrowserProfiles([]);
      return;
    }
    let cancelled = false;
    void tauriApi
      .listBrowserProfiles(settings.browserSource)
      .then((list) => {
        if (!cancelled) setBrowserProfiles(list);
      })
      .catch((err) => {
        if (!cancelled) {
          setBrowserProfiles([]);
          setBrowserSyncError(err instanceof Error ? err.message : String(err));
        }
      });
    return () => {
      cancelled = true;
    };
  }, [isDesktop, settings.authCookieMode, settings.browserSource]);

  const patch = async (partial: Partial<AppSettings>) => {
    await onUpdateSettings({ ...settings, ...partial });
  };

  const handlePickDir = async () => {
    const dir = await tauriApi.pickDirectory();
    if (dir) await patch({ downloadDir: dir });
  };

  const handlePickCookies = async () => {
    const file = await tauriApi.pickCookiesFile();
    if (!file) return;
    try {
      const stats = await tauriApi.analyzeCookiesFile(file);
      setCookieStats(stats);
      await patch({
        authCookieMode: 'cookiesFile',
        cookiesFilePath: file,
      });
      onToast(`${t.settingsCookiesFileApplied} (${stats.total})`);
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    }
  };

  const handleScanDownloadsCookies = async () => {
    const found = await tauriApi.scanDownloadsCookiesTxt();
    if (!found) {
      onToast(t.settingsCookiesNotFoundInDownloads);
      return;
    }
    try {
      const stats = await tauriApi.analyzeCookiesFile(found);
      setCookieStats(stats);
      await patch({
        authCookieMode: 'cookiesFile',
        cookiesFilePath: found,
      });
      onToast(`${t.settingsCookiesFileApplied} (${stats.total})`);
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    }
  };

  /** 將使用者貼上的 Netscape cookies.txt 或原始 Cookie Header 送交後端正規化並套用 */
  const handleImportPastedCookies = async () => {
    setImportingPasted(true);
    try {
      const res = await tauriApi.importCookiesText(pasteText, pasteDomain);
      setCookieStats(res.stats);
      setPasteText('');
      await patch({
        authCookieMode: 'cookiesFile',
        cookiesFilePath: res.path,
      });
      onToast(`${t.settingsPasteCookiesApplied} (${res.stats.total})`);
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    } finally {
      setImportingPasted(false);
    }
  };

  const handleSyncBrowser = async (overrideBrowser?: BrowserSource) => {
    const targetBrowser = overrideBrowser ?? settings.browserSource;
    const targetProfile = overrideBrowser ? undefined : settings.browserProfile || undefined;
    setSyncingAuth(true);
    setBrowserSyncError(null);
    try {
      const res = await tauriApi.syncBrowserCookies(targetBrowser, targetProfile);
      setCookieStats(res.stats);
      await patch({
        authCookieMode: 'browserSync',
        browserSource: targetBrowser,
        browserProfile: overrideBrowser ? '' : settings.browserProfile,
        browserCookiesCount: res.cookieCount,
      });
      onToast(`${res.cookieCount} Cookie(s) (${res.usedProfile})`);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      if (overrideBrowser) {
        await patch({ browserSource: overrideBrowser, browserProfile: '' });
      }
      setBrowserSyncError(msg);
      onToast(msg);
    } finally {
      setSyncingAuth(false);
    }
  };

  const handleClearLogin = async () => {
    await tauriApi.clearLoginCookies();
    setCookieStats(null);
    setBrowserSyncError(null);
    await patch({ browserCookiesCount: 0 });
    onToast(t.settingsClear);
  };

  const handleUpdateEngine = async () => {
    setUpdatingEngine(true);
    try {
      const res = await tauriApi.updateEngine(engineVersion);
      onEngineVersionUpdated(res.version);
      onToast(res.updated ? `${t.engineVersion}: ${res.version}` : t.upToDate);
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err));
    } finally {
      setUpdatingEngine(false);
    }
  };

  const handleViewLog = async () => {
    const content = await tauriApi.readDebugLogs();
    setLogModalContent(content.trim() || t.debugLogEmpty);
  };

  const handleExportLog = async () => {
    const out = await tauriApi.exportDebugLogs(settings.downloadDir);
    onToast(out ? out : t.debugLogEmpty);
  };

  const handleOpenLog = async () => {
    const content = await tauriApi.readDebugLogs();
    if (!content.trim()) {
      onToast(t.debugLogEmpty);
      return;
    }
    const p = await tauriApi.getDebugLogPath();
    await tauriApi.openLocalPath(p);
  };

  const handleClearLog = async () => {
    await tauriApi.clearDebugLogs();
    onToast(t.debugLogCleared);
  };

  return (
    <div className="mx-auto w-full max-w-[760px] space-y-5 pb-8">
      {/* 1. General & Organization */}
      <SectionBlock icon={<SlidersHorizontal className="h-4 w-4" />} title={t.settingsGeneral}>
        <button
          type="button"
          onClick={() => void handlePickDir()}
          className="flex w-full items-center justify-between gap-3 px-4 py-3 text-left hover:bg-black/5 dark:hover:bg-white/5"
        >
          <div className="flex min-w-0 flex-1 items-center gap-3">
            <Folder className="h-5 w-5 shrink-0 text-[var(--omni-text-muted)]" />
            <div className="min-w-0 flex-1">
              <div className="text-sm font-medium">{t.settingsDownloadDir}</div>
              <div className="truncate font-mono text-xs text-[var(--omni-text-muted)]">
                {settings.downloadDir}
              </div>
            </div>
          </div>
          <span className="font-mono text-xs text-[var(--omni-primary)]">Browse</span>
        </button>

        <Divider />

        <ResponsiveField icon={<FolderTree className="h-5 w-5" />} label={t.settingsFolderOrg}>
          <select
            value={settings.folderOrgMode}
            onChange={(e) => void patch({ folderOrgMode: e.target.value as FolderOrgMode })}
            className="omni-control w-full border border-[var(--omni-border)] bg-[var(--omni-surface-solid)] px-3 py-1.5 text-xs"
          >
            <option value="flat">{t.folderOrgFlat}</option>
            <option value="byPlatform">{t.folderOrgByPlatform}</option>
            <option value="byPlatformAndUploader">{t.folderOrgByPlatformUploader}</option>
          </select>
        </ResponsiveField>

        <Divider />

        <ToggleRow
          icon={<CheckCircle2 className="h-5 w-5" />}
          label={t.settingsSkipDuplicates}
          checked={!settings.skipDuplicates}
          onChange={(v) => void patch({ skipDuplicates: !v })}
        />

        <Divider />

        {/* Max Concurrent */}
        <div className="px-4 py-3">
          <div className="flex items-center justify-between gap-3">
            <div className="flex items-center gap-3">
              <Gauge className="h-5 w-5 text-[var(--omni-text-muted)]" />
              <span className="text-sm font-medium">{t.settingsMaxConcurrent}</span>
            </div>
            <span className="rounded-full bg-[var(--omni-primary-container)] px-2.5 py-0.5 font-mono text-xs font-bold text-[var(--omni-on-primary-container)]">
              {settings.maxConcurrentDownloads}
            </span>
          </div>
          <input
            type="range"
            min={1}
            max={5}
            value={settings.maxConcurrentDownloads}
            onChange={(e) => void patch({ maxConcurrentDownloads: Number(e.target.value) })}
            className="mt-2 w-full accent-[var(--omni-primary)]"
          />
        </div>

        <Divider />

        {/* Multi-thread fragments */}
        <div className="px-4 py-3">
          <div className="flex items-center justify-between gap-3">
            <div className="flex items-center gap-3">
              <RefreshCw className="h-5 w-5 text-[var(--omni-text-muted)]" />
              <span className="text-sm font-medium">{t.settingsConcurrentFragments}</span>
            </div>
            <span className="rounded-full bg-[var(--omni-primary-container)] px-2.5 py-0.5 font-mono text-xs font-bold text-[var(--omni-on-primary-container)]">
              {settings.concurrentFragments}x
            </span>
          </div>
          <input
            type="range"
            min={1}
            max={8}
            value={settings.concurrentFragments}
            onChange={(e) => void patch({ concurrentFragments: Number(e.target.value) })}
            className="mt-2 w-full accent-[var(--omni-primary)]"
          />
        </div>

        <Divider />

        <ResponsiveField icon={<Gauge className="h-5 w-5" />} label={t.settingsRateLimit}>
          <input
            type="text"
            value={settings.rateLimit}
            onChange={(e) => void patch({ rateLimit: e.target.value })}
            placeholder={t.settingsRateLimitHint}
            className="omni-control w-full border border-[var(--omni-border)] bg-[var(--omni-surface-solid)] px-3 py-1.5 font-mono text-xs"
          />
        </ResponsiveField>

        <Divider />

        <ResponsiveField
          icon={<SlidersHorizontal className="h-5 w-5" />}
          label={t.settingsDefaultVideoContainer}
        >
          <select
            value={settings.defaultVideoContainer}
            onChange={(e) =>
              void patch({ defaultVideoContainer: e.target.value as VideoContainer })
            }
            className="omni-control w-full border border-[var(--omni-border)] bg-[var(--omni-surface-solid)] px-3 py-1.5 text-xs"
          >
            <option value="mp4">MP4</option>
            <option value="mkv">MKV</option>
            <option value="webm">WEBM</option>
          </select>
        </ResponsiveField>

        <Divider />

        <ResponsiveField
          icon={<SlidersHorizontal className="h-5 w-5" />}
          label={t.settingsDefaultAudioFormat}
        >
          <select
            value={settings.defaultAudioFormat}
            onChange={(e) => void patch({ defaultAudioFormat: e.target.value as AudioFormat })}
            className="omni-control w-full border border-[var(--omni-border)] bg-[var(--omni-surface-solid)] px-3 py-1.5 text-xs"
          >
            <option value="mp3">MP3</option>
            <option value="m4a">M4A</option>
            <option value="flac">FLAC</option>
            <option value="opus">OPUS</option>
            <option value="wav">WAV</option>
          </select>
        </ResponsiveField>

        <Divider />

        <ResponsiveField
          icon={<SlidersHorizontal className="h-5 w-5" />}
          label={t.settingsFilenameTemplate}
        >
          <select
            value={settings.filenameTemplate}
            onChange={(e) =>
              void patch({ filenameTemplate: e.target.value as FilenameTemplate })
            }
            className="omni-control w-full border border-[var(--omni-border)] bg-[var(--omni-surface-solid)] px-3 py-1.5 text-xs"
          >
            <option value="title">{t.tplTitle}</option>
            <option value="uploaderTitle">{t.tplUploaderTitle}</option>
            <option value="titleResolution">{t.tplTitleResolution}</option>
            <option value="titleId">{t.tplTitleId}</option>
          </select>
        </ResponsiveField>
      </SectionBlock>

      {/* 2. Workflow & Notifications */}
      <SectionBlock icon={<ClipboardCheck className="h-4 w-4" />} title={t.settingsConvenience}>
        <ToggleRow
          icon={<ClipboardCheck className="h-5 w-5" />}
          label={t.settingsClipboardDetect}
          checked={settings.clipboardAutoDetect}
          onChange={(v) => void patch({ clipboardAutoDetect: v })}
        />
        {isDesktop ? (
          <>
            <Divider />
            <ToggleRow
              icon={<SlidersHorizontal className="h-5 w-5" />}
              label={t.settingsMinimizeToTray}
              checked={settings.minimizeToTray}
              onChange={(v) => void patch({ minimizeToTray: v })}
            />
          </>
        ) : null}
        <Divider />
        <ToggleRow
          icon={<Bell className="h-5 w-5" />}
          label={t.settingsNotifications}
          checked={settings.enableNotifications}
          onChange={(v) => void patch({ enableNotifications: v })}
        />
        {isDesktop ? (
          <>
            <Divider />
            <ToggleRow
              icon={<Folder className="h-5 w-5" />}
              label={t.settingsAutoOpenFolder}
              checked={settings.autoOpenFolderOnComplete}
              onChange={(v) => void patch({ autoOpenFolderOnComplete: v })}
            />
          </>
        ) : null}
      </SectionBlock>

      {/* 3. Login & Network Authentication */}
      <SectionBlock icon={<Shield className="h-4 w-4" />} title={t.settingsNetworkAuth}>
        <ResponsiveField icon={<KeyRound className="h-5 w-5" />} label={t.settingsAuthMode}>
          <select
            value={settings.authCookieMode}
            onChange={(e) => void patch({ authCookieMode: e.target.value as AuthCookieMode })}
            className="omni-control w-full border border-[var(--omni-border)] bg-[var(--omni-surface-solid)] px-3 py-1.5 text-xs"
          >
            <option value="none">{t.authNone}</option>
            {isDesktop ? <option value="browserSync">{t.authBrowserSync}</option> : null}
            <option value="cookiesFile">{t.authCookiesFile}</option>
          </select>
        </ResponsiveField>

        {/* Android 沙盒限制說明：解釋為何無瀏覽器直讀選項並引導使用 cookies.txt／貼上匯入 */}
        {!isDesktop ? (
          <div className="mx-4 mb-3 rounded-lg border border-sky-500/30 bg-sky-500/10 px-3 py-2 text-[11px] leading-relaxed text-sky-900 dark:text-sky-200">
            {t.settingsAndroidCookieNotice}
          </div>
        ) : null}

        {/* Browser Sync Controls */}
        {isDesktop && settings.authCookieMode === 'browserSync' ? (
          <>
            <Divider />
            <div className="space-y-3 px-4 py-3">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <span className="text-xs font-semibold">{t.settingsSelectBrowser}</span>
                <select
                  value={settings.browserSource}
                  onChange={(e) => {
                    setBrowserSyncError(null);
                    void patch({
                      browserSource: e.target.value as BrowserSource,
                      browserProfile: '',
                    });
                  }}
                  className="omni-control border border-[var(--omni-border)] bg-[var(--omni-surface-solid)] px-2.5 py-1 text-xs"
                >
                  {(
                    [
                      ['chrome', 'Google Chrome'],
                      ['edge', 'Microsoft Edge'],
                      ['firefox', 'Firefox'],
                      ['brave', 'Brave'],
                      ['safari', 'Safari (macOS)'],
                      ['chromium', 'Chromium'],
                    ] as [BrowserSource, string][]
                  ).map(([src, label]) => {
                    const info = detectedBrowsers.find((b) => b.source === src);
                    const suffix = info
                      ? info.detected
                        ? ` (${t.settingsBrowserInstalledTag}${info.profileCount > 0 ? ` · ${info.profileCount}` : ''})`
                        : ` (${t.settingsBrowserNotDetected})`
                      : '';
                    return (
                      <option key={src} value={src}>
                        {label}
                        {suffix}
                      </option>
                    );
                  })}
                </select>
              </div>

              {/* 瀏覽器多重設定檔（Profile）選擇器：讓使用者指定個人／工作或 Beta/Canary 設定檔 */}
              {browserProfiles.length > 0 ? (
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <span className="text-xs font-semibold">{t.settingsSelectBrowserProfile}</span>
                  <select
                    aria-label={t.settingsSelectBrowserProfile}
                    value={settings.browserProfile}
                    onChange={(e) => {
                      setBrowserSyncError(null);
                      void patch({ browserProfile: e.target.value });
                    }}
                    className="omni-control max-w-full border border-[var(--omni-border)] bg-[var(--omni-surface-solid)] px-2.5 py-1 text-xs"
                  >
                    <option value="">{t.settingsProfileAuto}</option>
                    {browserProfiles.map((p) => (
                      <option key={p.profilePath} value={p.profilePath}>
                        {p.browserChannel} · {p.displayName} ({p.id}
                        {p.isLastUsed ? ` · ${t.settingsProfileLastUsed}` : ''})
                      </option>
                    ))}
                  </select>
                </div>
              ) : null}

              <label className="flex cursor-pointer items-center gap-2 text-xs text-[var(--omni-text-muted)]">
                <input
                  type="checkbox"
                  checked={settings.autoSyncBrowserCookies}
                  onChange={(e) => void patch({ autoSyncBrowserCookies: e.target.checked })}
                  className="accent-[var(--omni-primary)]"
                />
                <span>{t.settingsAutoSyncBrowser}</span>
              </label>

              <div className="flex flex-wrap items-center gap-2">
                <button
                  type="button"
                  disabled={syncingAuth}
                  onClick={() => void handleSyncBrowser()}
                  className="omni-primary-btn inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold"
                >
                  <RefreshCw className={`h-3.5 w-3.5 ${syncingAuth ? 'animate-spin' : ''}`} />
                  {t.settingsSyncBrowserNow}
                </button>
                {settings.browserCookiesCount > 0 ? (
                  <button
                    type="button"
                    onClick={() => void handleClearLogin()}
                    className="omni-control inline-flex items-center gap-1.5 border border-[var(--omni-border)] px-3 py-1.5 text-xs font-semibold text-red-500"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                    {t.settingsClearLogin}
                  </button>
                ) : null}
                <span className="font-mono text-xs text-[var(--omni-text-muted)]">
                  {t.settingsBrowserCookieCount}: {settings.browserCookiesCount}
                </span>
              </div>

              {/* 各站有效 Cookie 筆數分佈 */}
              {cookieStats && cookieStats.total > 0 ? (
                <CookieStatsBar stats={cookieStats} />
              ) : null}

              {/* 一鍵開啟系統瀏覽器登入指定平台 */}
              <div className="space-y-1.5 rounded-lg border border-[var(--omni-border)] bg-[var(--omni-surface-muted)] p-2.5">
                <div className="text-[11px] font-medium text-[var(--omni-text-muted)]">
                  {t.settingsOpenBrowserLogin}
                </div>
                <div className="flex flex-wrap gap-1.5">
                  {LOGIN_PRESETS.map((p) => (
                    <button
                      key={p.label}
                      type="button"
                      onClick={() => void tauriApi.openExternalUrl(p.url)}
                      className="omni-control inline-flex items-center gap-1 border border-[var(--omni-border)] bg-[var(--omni-surface-solid)] px-2.5 py-1 text-xs font-semibold hover:bg-black/5 dark:hover:bg-white/10"
                    >
                      <ExternalLink className="h-3 w-3" />
                      {p.label}
                    </button>
                  ))}
                </div>
              </div>

              {/* macOS 權限／鑰匙圈錯誤診斷、系統設定一鍵導引與 Firefox 備援 */}
              {browserSyncError ? (
                <div className="space-y-2 rounded-lg border border-amber-500/40 bg-amber-500/10 p-2.5 text-xs text-amber-900 dark:text-amber-200">
                  <p className="leading-relaxed">{browserSyncError}</p>
                  <div className="flex flex-wrap gap-2">
                    {/完全磁碟取用權限|Full Disk Access|permission|operation not permitted/i.test(
                      browserSyncError
                    ) ? (
                      <button
                        type="button"
                        onClick={() => {
                          void tauriApi
                            .openMacosPrivacySettings()
                            .catch((err) => onToast(err instanceof Error ? err.message : String(err)));
                        }}
                        className="omni-control inline-flex items-center gap-1.5 border border-amber-500/50 bg-[var(--omni-surface-solid)] px-2.5 py-1 text-xs font-semibold hover:bg-black/5 dark:hover:bg-white/10"
                      >
                        <Shield className="h-3.5 w-3.5" />
                        {t.settingsOpenMacosPrivacy}
                      </button>
                    ) : null}
                    {settings.browserSource !== 'firefox' ? (
                      <button
                        type="button"
                        disabled={syncingAuth}
                        onClick={() => void handleSyncBrowser('firefox')}
                        className="omni-tonal-btn inline-flex items-center gap-1.5 px-2.5 py-1 text-xs font-semibold"
                      >
                        <RefreshCw className="h-3.5 w-3.5" />
                        {t.settingsSwitchToFirefox}
                      </button>
                    ) : null}
                  </div>
                </div>
              ) : null}
            </div>
          </>
        ) : null}

        {/* Manual cookies.txt picker, paste import & Downloads auto-scan */}
        {settings.authCookieMode === 'cookiesFile' ? (
          <>
            <Divider />
            <div className="space-y-3 px-4 py-3">
              <div className="flex items-start gap-3">
                <Cookie className="h-5 w-5 shrink-0 text-[var(--omni-text-muted)]" />
                <div className="min-w-0 flex-1">
                  <div className="text-sm font-medium">cookies.txt</div>
                  <div className="truncate font-mono text-xs text-[var(--omni-text-muted)]">
                    {settings.cookiesFilePath || '—'}
                  </div>
                </div>
              </div>

              <div className="flex flex-wrap gap-2">
                <button
                  type="button"
                  onClick={() => void handlePickCookies()}
                  className="omni-tonal-btn inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold"
                >
                  <Upload className="h-3.5 w-3.5" />
                  {t.settingsPickCookies}
                </button>
                <button
                  type="button"
                  onClick={() => void handleScanDownloadsCookies()}
                  className="omni-control inline-flex items-center gap-1.5 border border-[var(--omni-border)] px-3 py-1.5 text-xs font-semibold hover:bg-black/5 dark:hover:bg-white/10"
                >
                  <FolderSearch className="h-3.5 w-3.5" />
                  {t.settingsScanDownloadsCookies}
                </button>
                <button
                  type="button"
                  onClick={() => setPastePanelOpen((prev) => !prev)}
                  className="omni-control inline-flex items-center gap-1.5 border border-[var(--omni-border)] px-3 py-1.5 text-xs font-semibold hover:bg-black/5 dark:hover:bg-white/10"
                >
                  <ClipboardCheck className="h-3.5 w-3.5" />
                  {pastePanelOpen ? t.settingsPasteCookiesHide : t.settingsPasteCookiesToggle}
                </button>
                {settings.cookiesFilePath ? (
                  <button
                    type="button"
                    onClick={() => {
                      setCookieStats(null);
                      void patch({ cookiesFilePath: '' });
                    }}
                    className="omni-control border border-[var(--omni-border)] px-3 py-1.5 text-xs font-semibold"
                  >
                    {t.settingsClear}
                  </button>
                ) : null}
              </div>

              {/* 貼上 Cookie 文字直接匯入（支援 Netscape cookies.txt 或原始 Cookie: Header，避開 Android content:// 限制） */}
              {pastePanelOpen ? (
                <div className="space-y-2.5 rounded-lg border border-[var(--omni-border)] bg-[var(--omni-surface-muted)] p-3">
                  <div className="text-xs font-semibold">{t.settingsPasteCookiesTitle}</div>
                  <p className="text-[11px] leading-relaxed text-[var(--omni-text-muted)]">
                    {t.settingsPasteCookiesHint}
                  </p>
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <span className="text-[11px] font-medium text-[var(--omni-text-muted)]">
                      {t.settingsPasteCookiesDomain}
                    </span>
                    <select
                      aria-label={t.settingsPasteCookiesDomain}
                      value={pasteDomain}
                      onChange={(e) => setPasteDomain(e.target.value)}
                      className="omni-control border border-[var(--omni-border)] bg-[var(--omni-surface-solid)] px-2.5 py-1 text-xs"
                    >
                      {COOKIE_DOMAIN_PRESETS.map((item) => (
                        <option key={item.value} value={item.value}>
                          {item.label}
                        </option>
                      ))}
                    </select>
                  </div>
                  <textarea
                    rows={4}
                    value={pasteText}
                    onChange={(e) => setPasteText(e.target.value)}
                    placeholder={t.settingsPasteCookiesPlaceholder}
                    className="omni-control w-full border border-[var(--omni-border)] bg-[var(--omni-surface-solid)] p-2.5 font-mono text-[11px] leading-relaxed outline-none focus:border-[var(--omni-primary)]"
                  />
                  <div className="flex justify-end">
                    <button
                      type="button"
                      disabled={importingPasted || !pasteText.trim()}
                      onClick={() => void handleImportPastedCookies()}
                      className="omni-primary-btn inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold disabled:opacity-50"
                    >
                      <Save className="h-3.5 w-3.5" />
                      {t.settingsPasteCookiesApply}
                    </button>
                  </div>
                </div>
              ) : null}

              {cookieStats && cookieStats.total > 0 ? (
                <CookieStatsBar stats={cookieStats} />
              ) : null}

              {/* 一鍵開啟系統瀏覽器登入指定平台（行動版與桌面版皆適用） */}
              <div className="space-y-1.5 rounded-lg border border-[var(--omni-border)] bg-[var(--omni-surface-muted)] p-2.5">
                <div className="text-[11px] font-medium text-[var(--omni-text-muted)]">
                  {t.settingsOpenBrowserLogin}
                </div>
                <div className="flex flex-wrap gap-1.5">
                  {LOGIN_PRESETS.map((p) => (
                    <button
                      key={p.label}
                      type="button"
                      onClick={() => void tauriApi.openExternalUrl(p.url)}
                      className="omni-control inline-flex items-center gap-1 border border-[var(--omni-border)] bg-[var(--omni-surface-solid)] px-2.5 py-1 text-xs font-semibold hover:bg-black/5 dark:hover:bg-white/10"
                    >
                      <ExternalLink className="h-3 w-3" />
                      {p.label}
                    </button>
                  ))}
                </div>
              </div>

              <p className="text-[11px] leading-relaxed text-[var(--omni-text-muted)]">
                {isDesktop ? t.settingsCookieDropHint : t.settingsMobileCookieGuide}
              </p>
            </div>
          </>
        ) : null}

        <Divider />

        <ResponsiveField icon={<Globe className="h-5 w-5" />} label={t.settingsProxy}>
          <input
            type="text"
            value={settings.proxyUrl}
            onChange={(e) => void patch({ proxyUrl: e.target.value })}
            placeholder={t.settingsProxyHint}
            className="omni-control w-full border border-[var(--omni-border)] bg-[var(--omni-surface-solid)] px-3 py-1.5 font-mono text-xs"
          />
        </ResponsiveField>
      </SectionBlock>

      {/* 4. Appearance & Language */}
      <SectionBlock icon={<Palette className="h-4 w-4" />} title={t.settingsAppearance}>
        <ResponsiveField icon={<Palette className="h-5 w-5" />} label={t.settingsGuiStyle}>
          {/* 固定採 2 欄 × 3 列（2×3）網格排列 6 款視覺風格，確保桌面與窄版視窗皆不擁擠 */}
          <div className="grid w-full grid-cols-2 gap-2">
            {(
              [
                ['proBlue', t.styleProBlue],
                ['emerald', t.styleEmerald],
                ['amberStudio', t.styleAmberStudio],
                ['auroraViolet', t.styleAuroraViolet],
                ['monochrome', t.styleMonochrome],
                ['roseCrimson', t.styleRoseCrimson],
              ] as [GuiStyle, string][]
            ).map(([styleId, label]) => {
              const token = GUI_STYLE_TOKENS[styleId];
              const active = settings.guiStyle === styleId;
              return (
                <button
                  key={styleId}
                  type="button"
                  onClick={() => void patch({ guiStyle: styleId })}
                  className={`inline-flex items-center justify-center gap-1.5 rounded-full border px-2.5 py-1.5 text-xs font-medium transition ${
                    active
                      ? 'border-[var(--omni-primary)] bg-[var(--omni-primary-container)] shadow-xs'
                      : 'border-[var(--omni-border)] hover:bg-black/5 dark:hover:bg-white/5'
                  }`}
                >
                  <span
                    className="h-2.5 w-2.5 shrink-0 rounded-full"
                    style={{ backgroundColor: token.seedColor }}
                  />
                  <span className="truncate">{label}</span>
                </button>
              );
            })}
          </div>
        </ResponsiveField>

        <Divider />

        <ResponsiveField icon={<Palette className="h-5 w-5" />} label={t.settingsTheme}>
          <select
            value={settings.themeMode}
            onChange={(e) => void patch({ themeMode: e.target.value as ThemeMode })}
            className="omni-control w-full border border-[var(--omni-border)] bg-[var(--omni-surface-solid)] px-3 py-1.5 text-xs"
          >
            <option value="system">{t.themeSystem}</option>
            <option value="light">{t.themeLight}</option>
            <option value="dark">{t.themeDark}</option>
          </select>
        </ResponsiveField>

        <Divider />

        <ResponsiveField icon={<Globe className="h-5 w-5" />} label={t.settingsLanguage}>
          <select
            value={settings.localeCode ?? ''}
            onChange={(e) => void patch({ localeCode: e.target.value || null })}
            className="omni-control w-full border border-[var(--omni-border)] bg-[var(--omni-surface-solid)] px-3 py-1.5 text-xs"
          >
            <option value="">{t.langSystem}</option>
            <option value="zh_TW">繁體中文</option>
            <option value="en">English</option>
          </select>
        </ResponsiveField>
      </SectionBlock>

      {/* 5. Engine */}
      <SectionBlock icon={<Cpu className="h-4 w-4" />} title={t.settingsEngine}>
        <div className="flex flex-wrap items-center justify-between gap-3 px-4 py-3">
          <div className="flex items-center gap-3">
            <Cpu className="h-5 w-5 text-[var(--omni-text-muted)]" />
            <div>
              <div className="text-sm font-medium">{t.engineVersion}</div>
              <div className="font-mono text-xs text-[var(--omni-text-muted)]">
                {engineVersion}
              </div>
            </div>
          </div>
          <button
            type="button"
            disabled={updatingEngine}
            onClick={() => void handleUpdateEngine()}
            className="omni-tonal-btn inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${updatingEngine ? 'animate-spin' : ''}`} />
            {updatingEngine ? t.engineUpdating : t.engineUpdateNow}
          </button>
        </div>

        <Divider />

        <ToggleRow
          icon={<RefreshCw className="h-5 w-5" />}
          label={t.engineAutoUpdate}
          checked={settings.autoCheckEngineUpdate}
          onChange={(v) => void patch({ autoCheckEngineUpdate: v })}
        />
      </SectionBlock>

      {/* 6. Diagnostics & Debug */}
      <SectionBlock icon={<Bug className="h-4 w-4" />} title={t.settingsDebug}>
        <ToggleRow
          icon={<Bug className="h-5 w-5" />}
          label={t.debugModeTitle}
          subtitle={t.debugModeSubtitle}
          checked={settings.debugMode}
          onChange={(v) => void patch({ debugMode: v })}
        />

        <Divider />

        <div className="space-y-2.5 px-4 py-3">
          <div>
            <div className="text-sm font-medium">{t.debugLogFile}</div>
            <div className="break-all font-mono text-xs text-[var(--omni-text-muted)]">
              {logPath || 'omnifetch_debug.log'}
            </div>
          </div>
          <div className="flex flex-wrap gap-2">
            <button
              type="button"
              onClick={() => void handleViewLog()}
              className="omni-tonal-btn inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold"
            >
              <Copy className="h-3.5 w-3.5" />
              {t.debugViewLog}
            </button>
            <button
              type="button"
              onClick={() => void handleExportLog()}
              className="omni-control inline-flex items-center gap-1.5 border border-[var(--omni-border)] px-3 py-1.5 text-xs font-semibold"
            >
              <Save className="h-3.5 w-3.5" />
              {t.debugExportLog}
            </button>
            <button
              type="button"
              onClick={() => void handleOpenLog()}
              className="omni-control inline-flex items-center gap-1.5 border border-[var(--omni-border)] px-3 py-1.5 text-xs font-semibold"
            >
              <ExternalLink className="h-3.5 w-3.5" />
              {t.debugOpenLog}
            </button>
            <button
              type="button"
              onClick={() => void handleClearLog()}
              className="omni-control inline-flex items-center gap-1.5 border border-[var(--omni-border)] px-3 py-1.5 text-xs font-semibold text-red-500"
            >
              <Trash2 className="h-3.5 w-3.5" />
              {t.debugClearLog}
            </button>
          </div>
        </div>
      </SectionBlock>

      {/* 7. About (NO App Version Update button) */}
      <SectionBlock icon={<Info className="h-4 w-4" />} title={t.settingsAbout}>
        <div className="flex items-center gap-3 px-4 py-3">
          <Info className="h-5 w-5 text-[var(--omni-text-muted)]" />
          <div>
            <div className="text-sm font-medium">{t.appVersion}</div>
            <div className="font-mono text-xs text-[var(--omni-text-muted)]">
              v2.0.0 · GNU GPLv3
            </div>
          </div>
        </div>
      </SectionBlock>

      {/* Debug Log Modal */}
      {logModalContent !== null ? (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4 backdrop-blur-xs">
          <OmniCard className="flex max-h-[80vh] w-full max-w-[680px] flex-col p-4">
            <div className="mb-2 flex items-center justify-between">
              <div className="flex items-center gap-2 font-bold">
                <Bug className="h-4 w-4 text-[var(--omni-primary)]" />
                {t.settingsDebug}
              </div>
            </div>
            <pre className="min-h-48 flex-1 overflow-auto rounded-lg bg-[#0F172A] p-3 font-mono text-xs text-slate-200 whitespace-pre-wrap">
              {logModalContent}
            </pre>
            <div className="mt-3 flex justify-end gap-2">
              <button
                type="button"
                onClick={async () => {
                  await tauriApi.writeClipboardText(logModalContent);
                  setLogModalContent(null);
                  onToast(t.debugLogCopied);
                }}
                className="omni-primary-btn inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold"
              >
                <Copy className="h-3.5 w-3.5" />
                {t.debugViewLog}
              </button>
              <button
                type="button"
                onClick={() => setLogModalContent(null)}
                className="omni-control border border-[var(--omni-border)] px-3 py-1.5 text-xs font-semibold"
              >
                {t.closeBtn}
              </button>
            </div>
          </OmniCard>
        </div>
      ) : null}
    </div>
  );
}

function SectionBlock({
  icon,
  title,
  children,
}: {
  icon: React.ReactNode;
  title: string;
  children: React.ReactNode;
}) {
  return (
    <section className="space-y-2">
      <div className="flex items-center gap-1.5 px-1 text-xs font-bold text-[var(--omni-primary)]">
        {icon}
        <span>{title}</span>
      </div>
      <OmniCard className="overflow-hidden">{children}</OmniCard>
    </section>
  );
}

function Divider() {
  return <div className="mx-4 h-px bg-[var(--omni-border)]" />;
}

function ResponsiveField({
  icon,
  label,
  children,
}: {
  icon: React.ReactNode;
  label: string;
  children: React.ReactNode;
}) {
  return (
    <div className="flex flex-col gap-2 px-4 py-3 min-[560px]:flex-row min-[560px]:items-center min-[560px]:justify-between">
      <div className="flex items-center gap-3">
        <span className="shrink-0 text-[var(--omni-text-muted)]">{icon}</span>
        <span className="text-sm font-medium">{label}</span>
      </div>
      <div className="w-full min-[560px]:w-64">{children}</div>
    </div>
  );
}

function ToggleRow({
  icon,
  label,
  subtitle,
  checked,
  onChange,
}: {
  icon: React.ReactNode;
  label: string;
  subtitle?: string;
  checked: boolean;
  onChange: (next: boolean) => void;
}) {
  return (
    <label className="flex cursor-pointer items-center justify-between gap-3 px-4 py-3">
      <div className="flex min-w-0 flex-1 items-start gap-3">
        <span className="mt-0.5 shrink-0 text-[var(--omni-text-muted)]">{icon}</span>
        <div className="min-w-0 flex-1">
          <div className="text-sm font-medium">{label}</div>
          {subtitle ? (
            <div className="mt-0.5 text-xs text-[var(--omni-text-muted)]">{subtitle}</div>
          ) : null}
        </div>
      </div>
      <input
        type="checkbox"
        checked={checked}
        onChange={(e) => onChange(e.target.checked)}
        className="h-4 w-4 shrink-0 accent-[var(--omni-primary)]"
      />
    </label>
  );
}
