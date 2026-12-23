import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { Download, History, ListVideo, Settings } from 'lucide-react';
import appIconUrl from '../assets/app_icon.png';
import { formatUnknownError, tauriApi } from './api/tauri';
import { ClipboardSnifferBar } from './components/ClipboardSnifferBar';
import { EngineGate } from './components/EngineGate';
import { AmbientBackdrop } from './components/OmniCard';
import { getDictionary, I18nProvider } from './i18n';
import { DiscoverPage } from './pages/DiscoverPage';
import { HistoryPage } from './pages/HistoryPage';
import { QueuePage } from './pages/QueuePage';
import { SettingsPage } from './pages/SettingsPage';
import { GUI_STYLE_TOKENS, resolveIsDark } from './theme/guiStyles';
import type { AppSettings, DownloadTask } from './types';
import { extractUniqueHttpUrls, looksLikeMediaUrl } from './utils/formatters';

type TabId = 'discover' | 'queue' | 'history' | 'settings';

export function App() {
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [tasks, setTasks] = useState<DownloadTask[]>([]);
  const [engineReady, setEngineReady] = useState(false);
  const [engineLoading, setEngineLoading] = useState(true);
  const [engineError, setEngineError] = useState<string | null>(null);
  const [engineVersion, setEngineVersion] = useState('...');
  const [isDesktop, setIsDesktop] = useState(true);

  const [activeTab, setActiveTab] = useState<TabId>('discover');
  const [pendingUrl, setPendingUrl] = useState<string | null>(null);
  const [pendingQuickUrl, setPendingQuickUrl] = useState<string | null>(null);
  const [clipboardUrl, setClipboardUrl] = useState<string | null>(null);
  const [dismissedClipboardUrls, setDismissedClipboardUrls] = useState<Set<string>>(
    () => new Set()
  );
  const [draggingOver, setDraggingOver] = useState(false);
  const [toastMsg, setToastMsg] = useState<string | null>(null);

  const settingsRef = useRef<AppSettings | null>(null);
  settingsRef.current = settings;

  const dict = useMemo(
    () => getDictionary(settings?.localeCode ?? null),
    [settings?.localeCode]
  );

  // 同步 CSS 變數、深色主題類別與原生表單控制項配色（colorScheme）至文件根節點
  useEffect(() => {
    const guiStyle = settings?.guiStyle ?? 'proBlue';
    const themeMode = settings?.themeMode ?? 'system';
    const token = GUI_STYLE_TOKENS[guiStyle] ?? GUI_STYLE_TOKENS.proBlue;
    const dark = resolveIsDark(themeMode);

    const root = document.documentElement;
    root.classList.toggle('dark', dark);
    root.style.colorScheme = dark ? 'dark' : 'light';
    root.style.setProperty('--omni-bg', dark ? token.bgDark : token.bgLight);
    root.style.setProperty('--omni-surface', dark ? token.surfaceDark : token.surfaceLight);
    root.style.setProperty(
      '--omni-surface-solid',
      dark ? token.surfaceSolidDark : token.surfaceSolidLight
    );
    root.style.setProperty('--omni-border', dark ? token.borderDark : token.borderLight);
    root.style.setProperty('--omni-primary', dark ? token.primaryDark : token.primaryLight);
    root.style.setProperty(
      '--omni-primary-end',
      dark ? token.primaryEndDark : token.primaryEndLight
    );
    root.style.setProperty('--omni-on-primary', dark ? '#0F172A' : '#FFFFFF');
    root.style.setProperty(
      '--omni-primary-container',
      dark ? token.primaryContainerDark : token.primaryContainerLight
    );
    root.style.setProperty(
      '--omni-on-primary-container',
      dark ? '#F8FAFC' : '#0F172A'
    );
    root.style.setProperty('--omni-glow-a', token.glowA);
    root.style.setProperty('--omni-glow-b', token.glowB);
    root.style.setProperty('--omni-card-radius', `${token.cardRadiusPx}px`);
    root.style.setProperty('--omni-control-radius', `${token.controlRadiusPx}px`);
  }, [settings?.guiStyle, settings?.themeMode]);

  const showToast = useCallback((msg: string) => {
    setToastMsg(msg);
  }, []);

  useEffect(() => {
    if (!toastMsg) return;
    const timer = setTimeout(() => setToastMsg(null), 3200);
    return () => clearTimeout(timer);
  }, [toastMsg]);

  const handleSaveSettings = useCallback(async (next: AppSettings) => {
    const saved = await tauriApi.saveSettings(next);
    setSettings(saved);
  }, []);

  const bootstrapEngine = useCallback(async (autoUpdateFlag: boolean) => {
    setEngineLoading(true);
    setEngineError(null);
    try {
      let status = await tauriApi.checkEngineStatus();
      if (!status.ready) {
        status = await tauriApi.setupEngine();
      } else if (autoUpdateFlag) {
        void tauriApi
          .updateEngine(status.version)
          .then((upd) => {
            if (upd.version) setEngineVersion(upd.version);
          })
          .catch(() => {});
      }
      setEngineVersion(status.version);
      setEngineReady(status.ready);
      if (!status.ready) {
        setEngineError(status.error ?? 'Engine verification failed');
      }
    } catch (err) {
      setEngineReady(false);
      setEngineError(formatUnknownError(err));
    } finally {
      setEngineLoading(false);
    }
  }, []);

  /**
   * 處理從視窗拖放進來的 cookies.txt 檔案路徑：
   * 驗證 Netscape HTTP Cookie 格式有效後，自動套用至設定並顯示各站筆數統計提示。
   */
  const handleDroppedCookiePath = useCallback(
    async (filePath: string) => {
      const current = settingsRef.current;
      if (!current) return;
      const d = getDictionary(current.localeCode ?? null);
      try {
        const stats = await tauriApi.analyzeCookiesFile(filePath);
        await handleSaveSettings({
          ...current,
          authCookieMode: 'cookiesFile',
          cookiesFilePath: filePath,
        });
        showToast(`${d.settingsCookiesFileApplied} (${stats.total})`);
      } catch (err) {
        showToast(err instanceof Error ? err.message : String(err));
      }
    },
    [handleSaveSettings, showToast]
  );

  useEffect(() => {
    let unlistenTasks: (() => void) | undefined;
    let unlistenShared: (() => void) | undefined;
    let unlistenPlugin: (() => void) | undefined;
    let unlistenTrayQuick: (() => void) | undefined;
    let unlistenAllDone: (() => void) | undefined;
    let unlistenDragDrop: (() => void) | undefined;

    (async () => {
      const [loadedSettings, initialTasks, desktopFlag] = await Promise.all([
        tauriApi.getSettings(),
        tauriApi.getTasks(),
        tauriApi.isDesktopPlatform(),
      ]);
      setSettings(loadedSettings);
      setTasks(initialTasks);
      setIsDesktop(desktopFlag);

      await bootstrapEngine(loadedSettings.autoCheckEngineUpdate);

      // 啟動背景靜默瀏覽器 Cookie 同步（僅桌面版且啟用自動同步時執行）
      if (
        desktopFlag &&
        loadedSettings.authCookieMode === 'browserSync' &&
        loadedSettings.autoSyncBrowserCookies
      ) {
        void tauriApi
          .syncBrowserCookies(
            loadedSettings.browserSource,
            loadedSettings.browserProfile || undefined
          )
          .then((res) => {
            setSettings((prev) =>
              prev ? { ...prev, browserCookiesCount: res.cookieCount } : prev
            );
          })
          .catch(() => {
            // 啟動背景靜默更新失敗時保持靜默，避免未開啟瀏覽器或首次啟動干擾操作
          });
      }

      unlistenTasks = await tauriApi.onTasksUpdated(setTasks);
      unlistenShared = await tauriApi.onSharedUrl((url) => {
        setActiveTab('discover');
        setPendingUrl(url);
      });

      // 系統匣右鍵「貼上連結並立即下載」：免開視窗直接將剪貼簿網址排入佇列
      unlistenTrayQuick = await tauriApi.onTrayQuickDownload(async () => {
        const current = settingsRef.current;
        if (!current) return;
        const text = await tauriApi.readClipboardText();
        const url = extractUniqueHttpUrls(text)[0];
        if (!url) {
          const d = getDictionary(current.localeCode ?? null);
          showToast(d.errors.invalidUrl);
          return;
        }
        await tauriApi.enqueueDownloads([
          {
            url,
            title: url,
            thumbnailUrl: null,
            mode: current.preferredDownloadMode,
            outputDir: current.downloadDir,
            formatId: null,
            audioFormatId: null,
            audioStrategy: current.preferredAudioStrategy,
            audioBitrateKbps: current.preferredAudioBitrateKbps,
            videoContainer: current.defaultVideoContainer,
            audioFormat: current.defaultAudioFormat,
            embedThumbnail: true,
            embedMetadata: true,
            subtitleLangs: [],
            embedSubtitles: false,
            clipStart: null,
            clipEnd: null,
            filenameTemplate: current.filenameTemplate,
            folderOrgMode: current.folderOrgMode,
            concurrentFragments: current.concurrentFragments,
            rateLimit: current.rateLimit.trim() || null,
            skipDuplicates: current.skipDuplicates,
            sponsorBlockCategories: [],
            splitChapters: false,
            cookiesFile: null,
            cookiesFromBrowser: null,
            proxyUrl: null,
          },
        ]);
      });

      // 佇列全部完成事件：若使用者啟用自動開啟資料夾選項，於背景自動呼喚系統檔案總管
      unlistenAllDone = await tauriApi.onAllDownloadsCompleted(() => {
        const current = settingsRef.current;
        if (current?.autoOpenFolderOnComplete && current.downloadDir) {
          void tauriApi.openLocalPath(current.downloadDir);
        }
      });

      // 視窗拖放 cookies.txt 檔偵測
      unlistenDragDrop = await tauriApi.onDragDropFiles((paths) => {
        const txtPath = paths.find((p) => p.toLowerCase().endsWith('.txt'));
        if (txtPath) {
          void handleDroppedCookiePath(txtPath);
        }
      });

      if (!desktopFlag) {
        unlistenPlugin = await tauriApi.onAndroidPluginEvents(
          (payload) => {
            void tauriApi.reportMobileProgress(payload);
          },
          (url) => {
            setActiveTab('discover');
            setPendingUrl(url);
          }
        );
      }

      const sharedStartupUrl = await tauriApi.consumeSharedUrl();
      if (sharedStartupUrl) {
        setActiveTab('discover');
        setPendingUrl(sharedStartupUrl);
      }
    })();

    return () => {
      unlistenTasks?.();
      unlistenShared?.();
      unlistenPlugin?.();
      unlistenTrayQuick?.();
      unlistenAllDone?.();
      unlistenDragDrop?.();
    };
  }, [bootstrapEngine, handleDroppedCookiePath, showToast]);

  // Smart clipboard sniffer on window focus
  useEffect(() => {
    if (!engineReady || !settings?.clipboardAutoDetect) return;
    const checkClipboard = async () => {
      const text = await tauriApi.readClipboardText();
      const firstUrl = extractUniqueHttpUrls(text)[0];
      if (
        firstUrl &&
        looksLikeMediaUrl(firstUrl) &&
        !dismissedClipboardUrls.has(firstUrl)
      ) {
        setClipboardUrl(firstUrl);
      }
    };
    void checkClipboard();
    window.addEventListener('focus', checkClipboard);
    return () => window.removeEventListener('focus', checkClipboard);
  }, [engineReady, settings?.clipboardAutoDetect, dismissedClipboardUrls]);

  const activeQueueCount = useMemo(
    () =>
      tasks.filter(
        (item) =>
          item.status === 'queued' ||
          item.status === 'fetching' ||
          item.status === 'downloading' ||
          item.status === 'postProcessing'
      ).length,
    [tasks]
  );

  const navItems: { id: TabId; label: string; icon: React.ReactNode; badge?: number }[] = [
    { id: 'discover', label: dict.navDiscover, icon: <Download className="h-5 w-5" /> },
    {
      id: 'queue',
      label: dict.navQueue,
      icon: <ListVideo className="h-5 w-5" />,
      badge: activeQueueCount,
    },
    { id: 'history', label: dict.navHistory, icon: <History className="h-5 w-5" /> },
    { id: 'settings', label: dict.navSettings, icon: <Settings className="h-5 w-5" /> },
  ];

  return (
    <I18nProvider value={dict}>
      <AmbientBackdrop>
        {!engineReady || !settings ? (
          <EngineGate
            loading={engineLoading}
            error={engineError}
            onRetry={() => void bootstrapEngine(settings?.autoCheckEngineUpdate ?? true)}
          />
        ) : (
          <div
            className="flex h-dvh w-full flex-col overflow-hidden min-[720px]:flex-row"
            onDragOver={(e) => {
              e.preventDefault();
              setDraggingOver(true);
            }}
            onDragLeave={() => setDraggingOver(false)}
            onDrop={(e) => {
              e.preventDefault();
              setDraggingOver(false);
              const droppedFiles = Array.from(e.dataTransfer.files || []) as Array<
                File & { path?: string }
              >;
              const droppedTxt = droppedFiles.find(
                (f) => f.name.toLowerCase().endsWith('.txt') && f.path
              );
              if (droppedTxt?.path) {
                void handleDroppedCookiePath(droppedTxt.path);
                return;
              }
              const raw =
                e.dataTransfer.getData('text/uri-list') ||
                e.dataTransfer.getData('text/plain');
              const first = extractUniqueHttpUrls(raw)[0];
              if (first) {
                setActiveTab('discover');
                setPendingUrl(first);
              }
            }}
          >
            {/* 行動版獨立固定頂部標題列（< 720px）：與系統狀態列保持安全距離且不隨內容捲動 */}
            <header className="flex shrink-0 items-center justify-between gap-2 border-b border-[var(--omni-border)] bg-[var(--omni-surface)] px-3.5 pt-[max(0.5rem,var(--omni-safe-top))] pb-2.5 backdrop-blur-xl min-[720px]:hidden">
              <div className="flex min-w-0 items-center gap-2.5">
                <img
                  src={appIconUrl}
                  alt={dict.appTitle}
                  className="h-8 w-8 shrink-0 rounded-xl shadow-xs ring-1 ring-white/15"
                />
                <div className="min-w-0">
                  <h1 className="truncate text-sm leading-tight font-bold tracking-wide">
                    {navItems.find((n) => n.id === activeTab)?.label ?? dict.appTitle}
                  </h1>
                  <p className="truncate text-[10px] font-medium text-[var(--omni-text-muted)]">
                    {dict.appTitle}
                  </p>
                </div>
              </div>
              <span className="shrink-0 rounded-full border border-[var(--omni-border)] bg-[var(--omni-surface-muted)] px-2.5 py-0.5 font-mono text-[10px] font-semibold text-[var(--omni-text-muted)]">
                yt-dlp {engineVersion}
              </span>
            </header>

            {/* Desktop Left Navigation Rail (>= 720px) */}
            <aside className="hidden w-24 shrink-0 flex-col items-center border-r border-[var(--omni-border)] bg-[var(--omni-surface)] py-5 backdrop-blur-xl min-[720px]:flex">
              <div className="mb-6 flex flex-col items-center gap-1.5">
                <div className="rounded-2xl p-1 shadow-[0_6px_20px_-4px_var(--omni-glow-a)] ring-1 ring-white/15">
                  <img
                    src={appIconUrl}
                    alt={dict.appTitle}
                    className="h-10 w-10 rounded-xl"
                  />
                </div>
                <span className="text-[11px] font-bold tracking-wide">{dict.appTitle}</span>
              </div>

              <nav className="flex w-full flex-col gap-2 px-2">
                {navItems.map((item) => {
                  const active = activeTab === item.id;
                  return (
                    <button
                      key={item.id}
                      type="button"
                      onClick={() => setActiveTab(item.id)}
                      className={`relative flex flex-col items-center gap-1 rounded-xl px-2 py-2.5 text-[11px] font-semibold transition ${
                        active
                          ? 'bg-[var(--omni-primary-container)] text-[var(--omni-on-primary-container)] shadow-sm ring-1 ring-[var(--omni-primary)]/25'
                          : 'text-[var(--omni-text-muted)] hover:bg-black/5 dark:hover:bg-white/5'
                      }`}
                    >
                      {active ? (
                        <span className="absolute top-2.5 bottom-2.5 left-0.5 w-1 rounded-full bg-[var(--omni-primary)]" />
                      ) : null}
                      {item.icon}
                      <span>{item.label}</span>
                      {item.badge && item.badge > 0 ? (
                        <span className="absolute top-1.5 right-2.5 rounded-full bg-[var(--omni-primary)] px-1.5 font-mono text-[10px] font-bold text-[var(--omni-on-primary)]">
                          {item.badge}
                        </span>
                      ) : null}
                    </button>
                  );
                })}
              </nav>
            </aside>

            {/* Main Content */}
            <main className="flex-1 overflow-y-auto overscroll-contain p-3 sm:p-5 min-[720px]:pb-6">
              {/* 桌面版頂部狀態卡片（>= 720px） */}
              <div className="mx-auto mb-3.5 hidden w-full max-w-[1120px] items-center justify-between gap-2 rounded-[var(--omni-card-radius)] border border-[var(--omni-border)] bg-[var(--omni-surface)] px-4 py-2.5 backdrop-blur-xl min-[720px]:flex">
                <div className="flex items-center gap-2.5">
                  <span className="h-2.5 w-2.5 rounded-full bg-[var(--omni-primary)] shadow-[0_0_10px_var(--omni-primary)]" />
                  <h1 className="text-sm font-bold tracking-wide">
                    {navItems.find((n) => n.id === activeTab)?.label ?? dict.appTitle}
                  </h1>
                </div>
                <div className="flex items-center gap-2 text-[11px] text-[var(--omni-text-muted)]">
                  <span className="rounded-full border border-[var(--omni-border)] bg-[var(--omni-surface-muted)] px-2.5 py-0.5 font-mono">
                    yt-dlp {engineVersion}
                  </span>
                  <span className="rounded-full bg-[var(--omni-primary-container)] px-2.5 py-0.5 font-semibold text-[var(--omni-on-primary-container)]">
                    {dict.appTitle}
                  </span>
                </div>
              </div>
              {clipboardUrl ? (
                <div className="mx-auto w-full max-w-[1120px]">
                  <ClipboardSnifferBar
                    url={clipboardUrl}
                    onAnalyze={(u) => {
                      setDismissedClipboardUrls((prev) => new Set(prev).add(u));
                      setClipboardUrl(null);
                      setActiveTab('discover');
                      setPendingUrl(u);
                    }}
                    onQuickDownload={(u) => {
                      setDismissedClipboardUrls((prev) => new Set(prev).add(u));
                      setClipboardUrl(null);
                      setActiveTab('discover');
                      setPendingQuickUrl(u);
                    }}
                    onDismiss={() => {
                      setDismissedClipboardUrls((prev) => new Set(prev).add(clipboardUrl));
                      setClipboardUrl(null);
                    }}
                  />
                </div>
              ) : null}

              {activeTab === 'discover' ? (
                <DiscoverPage
                  settings={settings}
                  pendingUrl={pendingUrl}
                  pendingQuickDownloadUrl={pendingQuickUrl}
                  onConsumePendingUrl={() => setPendingUrl(null)}
                  onConsumePendingQuickUrl={() => setPendingQuickUrl(null)}
                  onEnqueued={(count) => {
                    showToast(`${dict.tasksAdded} (${count})`);
                    setActiveTab('queue');
                  }}
                  onUpdateSettings={handleSaveSettings}
                  onToast={showToast}
                />
              ) : activeTab === 'queue' ? (
                <QueuePage tasks={tasks} />
              ) : activeTab === 'history' ? (
                <HistoryPage
                  tasks={tasks}
                  onReanalyze={(url) => {
                    setActiveTab('discover');
                    setPendingUrl(url);
                  }}
                  onToast={showToast}
                />
              ) : (
                <SettingsPage
                  settings={settings}
                  engineVersion={engineVersion}
                  isDesktop={isDesktop}
                  onUpdateSettings={handleSaveSettings}
                  onEngineVersionUpdated={setEngineVersion}
                  onToast={showToast}
                />
              )}
            </main>

            {/* 行動版固定底部導覽列（< 720px）：採彈性容器配置不遮擋內容，觸控熱區 >= 52px 並預留安全區 */}
            <nav className="flex shrink-0 items-center justify-around gap-1 border-t border-[var(--omni-border)] bg-[var(--omni-surface)] px-2 pt-1.5 pb-[max(0.5rem,var(--omni-safe-bottom))] backdrop-blur-xl min-[720px]:hidden">
              {navItems.map((item) => {
                const active = activeTab === item.id;
                return (
                  <button
                    key={item.id}
                    type="button"
                    onClick={() => setActiveTab(item.id)}
                    className={`relative flex min-h-[52px] flex-1 flex-col items-center justify-center gap-0.5 rounded-2xl px-2 py-1 text-[11px] font-semibold transition ${
                      active
                        ? 'bg-[var(--omni-primary-container)] text-[var(--omni-on-primary-container)] shadow-xs'
                        : 'text-[var(--omni-text-muted)] active:bg-black/5 dark:active:bg-white/10'
                    }`}
                  >
                    {item.icon}
                    <span className="truncate">{item.label}</span>
                    {item.badge && item.badge > 0 ? (
                      <span className="absolute top-1 right-2.5 rounded-full bg-[var(--omni-primary)] px-1.5 font-mono text-[10px] font-bold text-[var(--omni-on-primary)]">
                        {item.badge}
                      </span>
                    ) : null}
                  </button>
                );
              })}
            </nav>

            {/* Drag Overlay */}
            {draggingOver ? (
              <div className="pointer-events-none fixed inset-0 z-50 flex items-center justify-center bg-black/35 backdrop-blur-xs">
                <div className="omni-card border-2 border-dashed border-[var(--omni-primary)] px-8 py-6 text-base font-bold">
                  {dict.dropUrlHint}
                </div>
              </div>
            ) : null}
          </div>
        )}

        {/* Floating Toast：行動版動態避開較高的底部導覽列與安全區 */}
        {toastMsg ? (
          <div className="fixed right-4 bottom-[calc(4.75rem+var(--omni-safe-bottom))] z-50 max-w-[calc(100vw-2rem)] rounded-xl bg-slate-900 px-4 py-2.5 text-xs font-semibold text-white shadow-xl min-[720px]:bottom-5 dark:bg-slate-100 dark:text-slate-900">
            {toastMsg}
          </div>
        ) : null}
      </AmbientBackdrop>
    </I18nProvider>
  );
}
export default App;
