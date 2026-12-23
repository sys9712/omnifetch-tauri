import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { tauriApi } from '../api/tauri';
import App from '../App';
import type { DownloadTask } from '../types';

describe('OmniFetch App UI flows', () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    vi.spyOn(tauriApi, 'readClipboardText').mockResolvedValue('');
    vi.spyOn(tauriApi, 'getTasks').mockResolvedValue([]);
    vi.spyOn(tauriApi, 'isDesktopPlatform').mockResolvedValue(true);
    vi.spyOn(tauriApi, 'consumeSharedUrl').mockResolvedValue(null);
    vi.spyOn(tauriApi, 'onTasksUpdated').mockResolvedValue(() => {});
    vi.spyOn(tauriApi, 'onSharedUrl').mockResolvedValue(() => {});
    vi.spyOn(tauriApi, 'onTrayQuickDownload').mockResolvedValue(() => {});
    vi.spyOn(tauriApi, 'onAllDownloadsCompleted').mockResolvedValue(() => {});
    vi.spyOn(tauriApi, 'onDragDropFiles').mockResolvedValue(() => {});
  });

  it('blocks main UI behind EngineGate when engine setup fails, then unlocks on retry', async () => {
    vi.spyOn(tauriApi, 'checkEngineStatus').mockResolvedValue({
      ready: false,
      version: 'Not installed',
      hasFfmpeg: false,
      error: 'yt-dlp missing',
    });
    const setupMock = vi
      .spyOn(tauriApi, 'setupEngine')
      .mockRejectedValueOnce({ code: 'binaryMissing', rawMessage: 'Plugin initialize failed' })
      .mockResolvedValueOnce({
        ready: true,
        version: '2026.12.01',
        hasFfmpeg: true,
        error: null,
      });

    render(<App />);

    const retryBtn = await screen.findByRole('button', {
      name: /下載／重試安裝引擎|Download \/ Retry Engine Setup/,
    });
    expect(retryBtn).toBeInTheDocument();
    expect(setupMock).toHaveBeenCalledTimes(1);
    expect(screen.getByText(/Plugin initialize failed/)).toBeInTheDocument();
    expect(screen.queryByText(/\[object Object\]/)).not.toBeInTheDocument();

    fireEvent.click(retryBtn);

    await waitFor(() => {
      expect(screen.getByPlaceholderText(/貼上 YouTube|Paste video URL/)).toBeInTheDocument();
    });
  });

  it('shows 6 GUI styles, removes In-App Login Window, and provides Firefox fallback on Browser Sync error', async () => {
    vi.spyOn(tauriApi, 'checkEngineStatus').mockResolvedValue({
      ready: true,
      version: '2026.12.01',
      hasFfmpeg: true,
      error: null,
    });
    const syncMock = vi
      .spyOn(tauriApi, 'syncBrowserCookies')
      .mockRejectedValueOnce(new Error('macOS Keychain refused Chrome Safe Storage'))
      .mockResolvedValueOnce({
        cookieCount: 8,
        sessionFilePath: '/tmp/browser_sync_cookies.txt',
        usedProfile: 'Default',
        stats: { total: 8, threads: 3, instagram: 2, youtube: 2, xTwitter: 1, bilibili: 0 },
      });

    render(<App />);

    const settingsBtns = await screen.findAllByRole('button', { name: /設定|Settings/ });
    fireEvent.click(settingsBtns[0]);

    await waitFor(() => {
      expect(screen.getByText(/除錯模式|Debug Mode/)).toBeInTheDocument();
      expect(screen.getByText(/玫瑰緋紅|Rose Crimson/)).toBeInTheDocument();
    });

    // 確認內建安全登入視窗與檢查 App 更新按鈕均已移除
    expect(screen.queryByText(/App 內建安全登入視窗|Built-in Safe Login Window/)).not.toBeInTheDocument();
    expect(screen.queryByText(/檢查 App 新版本|Check for App Updates/)).not.toBeInTheDocument();

    // 切換至本機瀏覽器同步並觸發錯誤以測試 Firefox 一鍵備援與各站統計
    const authSelect = screen
      .getAllByRole('combobox')
      .find((el) => el.innerHTML.includes('browserSync'));
    expect(authSelect).toBeTruthy();
    fireEvent.change(authSelect!, { target: { value: 'browserSync' } });

    const syncBtn = await screen.findByRole('button', {
      name: /立即抽取同步 Cookie|Sync Browser Cookies Now/,
    });
    fireEvent.click(syncBtn);

    const firefoxBtn = await screen.findByRole('button', {
      name: /Firefox/,
    });
    fireEvent.click(firefoxBtn);

    await waitFor(() => {
      expect(syncMock).toHaveBeenCalledWith('firefox', undefined);
      expect(screen.getByText('Threads: 3')).toBeInTheDocument();
    });
  });

  it('lists browser profiles, passes selected profilePath to syncBrowserCookies, and shows macOS privacy button on permission error', async () => {
    vi.spyOn(tauriApi, 'checkEngineStatus').mockResolvedValue({
      ready: true,
      version: '2026.12.01',
      hasFfmpeg: true,
      error: null,
    });
    vi.spyOn(tauriApi, 'listBrowserProfiles').mockResolvedValue([
      {
        id: 'Default',
        displayName: '個人',
        browserChannel: 'Chrome',
        profilePath: '/Users/me/Library/Application Support/Google/Chrome/Default',
        cookiesDbPath: '/Users/me/Library/Application Support/Google/Chrome/Default/Network/Cookies',
        isLastUsed: true,
      },
      {
        id: 'Profile 1',
        displayName: '工作',
        browserChannel: 'Chrome Beta',
        profilePath: '/Users/me/Library/Application Support/Google/Chrome Beta/Profile 1',
        cookiesDbPath: '/Users/me/Library/Application Support/Google/Chrome Beta/Profile 1/Cookies',
        isLastUsed: false,
      },
    ]);
    const privacyMock = vi.spyOn(tauriApi, 'openMacosPrivacySettings').mockResolvedValue();
    const syncMock = vi
      .spyOn(tauriApi, 'syncBrowserCookies')
      .mockRejectedValueOnce(new Error('系統權限不足：完全磁碟取用權限尚未授權'));

    render(<App />);

    const settingsBtns = await screen.findAllByRole('button', { name: /設定|Settings/ });
    fireEvent.click(settingsBtns[0]);

    const authSelect = await waitFor(() => {
      const found = screen
        .getAllByRole('combobox')
        .find((el) => el.innerHTML.includes('browserSync'));
      expect(found).toBeTruthy();
      return found!;
    });
    fireEvent.change(authSelect, { target: { value: 'browserSync' } });

    const profileSelect = await screen.findByRole('combobox', {
      name: /瀏覽器設定檔|Browser Profile/,
    });
    fireEvent.change(profileSelect, {
      target: { value: '/Users/me/Library/Application Support/Google/Chrome Beta/Profile 1' },
    });

    const syncBtn = await screen.findByRole('button', {
      name: /立即抽取同步 Cookie|Sync Browser Cookies Now/,
    });
    fireEvent.click(syncBtn);

    await waitFor(() => {
      expect(syncMock).toHaveBeenCalledWith(
        'chrome',
        '/Users/me/Library/Application Support/Google/Chrome Beta/Profile 1'
      );
    });

    const privacyBtn = await screen.findByRole('button', {
      name: /開啟 macOS 完全磁碟取用權限設定|Open macOS Full Disk Access Settings/,
    });
    fireEvent.click(privacyBtn);
    await waitFor(() => {
      expect(privacyMock).toHaveBeenCalledTimes(1);
    });
  });

  it('filters History items via keyword search and triggers Re-analyze', async () => {
    vi.spyOn(tauriApi, 'checkEngineStatus').mockResolvedValue({
      ready: true,
      version: '2026.12.01',
      hasFfmpeg: true,
      error: null,
    });

    const completedTask: DownloadTask = {
      id: 'done-1',
      status: 'completed',
      progress: 1,
      totalBytes: 1024 * 1024,
      outputPath: '/tmp/OmniFetch/SampleVideo.mp4',
      logs: [],
      createdAt: 1,
      updatedAt: 2,
      request: {
        url: 'https://www.threads.com/@user/post/ABC123',
        title: 'Kumamoto Clip',
        mode: 'video',
        outputDir: '/tmp/OmniFetch',
        audioStrategy: 'transcode',
        audioBitrateKbps: 192,
        videoContainer: 'mp4',
        audioFormat: 'mp3',
        embedThumbnail: true,
        embedMetadata: true,
        subtitleLangs: [],
        embedSubtitles: false,
        filenameTemplate: 'title',
        folderOrgMode: 'flat',
        concurrentFragments: 4,
        skipDuplicates: false,
        sponsorBlockCategories: [],
        splitChapters: false,
      },
    };
    vi.spyOn(tauriApi, 'getTasks').mockResolvedValue([completedTask]);
    const fetchMock = vi.spyOn(tauriApi, 'fetchMetadata').mockResolvedValue({
      id: 'ABC123',
      url: completedTask.request.url,
      title: 'Kumamoto Clip',
      isPlaylist: false,
      entries: [],
      videoFormats: [],
      audioFormats: [],
      subtitles: [],
    });

    render(<App />);

    const historyBtns = await screen.findAllByRole('button', { name: /歷史|History/ });
    fireEvent.click(historyBtns[0]);

    expect(await screen.findByText('Kumamoto Clip')).toBeInTheDocument();

    const searchInput = screen.getByPlaceholderText(/搜尋標題|Search title/);
    fireEvent.change(searchInput, { target: { value: 'NotMatching' } });
    expect(screen.queryByText('Kumamoto Clip')).not.toBeInTheDocument();

    fireEvent.change(searchInput, { target: { value: 'Kumamoto' } });
    expect(await screen.findByText('Kumamoto Clip')).toBeInTheDocument();

    const reanalyzeBtn = screen.getByRole('button', { name: /重新解析|Re-analyze/ });
    fireEvent.click(reanalyzeBtn);

    await waitFor(() => {
      expect(fetchMock).toHaveBeenCalledWith('https://www.threads.com/@user/post/ABC123');
    });
  });

  it('shows Android cookie sandbox notice, paste-cookie import flow, and single-line ClipboardSnifferBar title', async () => {
    vi.spyOn(tauriApi, 'isDesktopPlatform').mockResolvedValue(false);
    vi.spyOn(tauriApi, 'checkEngineStatus').mockResolvedValue({
      ready: true,
      version: '2026.12.01',
      hasFfmpeg: true,
      error: null,
    });
    vi.spyOn(tauriApi, 'readClipboardText').mockResolvedValue(
      'https://www.threads.com/@demo/post/XYZ789'
    );
    const importMock = vi.spyOn(tauriApi, 'importCookiesText').mockResolvedValue({
      path: '/data/user/0/com.omnifetch.omnifetch/files/auth/imported_cookies.txt',
      stats: { total: 4, threads: 4, instagram: 0, youtube: 0, xTwitter: 0, bilibili: 0 },
    });

    render(<App />);

    // 驗證剪貼簿提示條顯示不折行標題與雙操作按鈕
    const clipTitle = await screen.findByText(/偵測到剪貼簿影音連結|Media URL detected in clipboard/i);
    expect(clipTitle.className).toContain('whitespace-nowrap');
    expect(
      screen.getByRole('button', { name: /^(立即解析|Analyze)$/ })
    ).toBeInTheDocument();
    expect(
      screen.getByRole('button', { name: /^(極速直下|Quick Download)$/ })
    ).toBeInTheDocument();

    // 切換至設定頁驗證 Android 沙盒提示與貼上匯入 Cookie
    const settingsBtns = await screen.findAllByRole('button', { name: /設定|Settings/ });
    fireEvent.click(settingsBtns[0]);

    expect(
      await screen.findByText(/Android 系統沙盒限制|Android sandboxing prevents/)
    ).toBeInTheDocument();

    const authSelect = screen
      .getAllByRole('combobox')
      .find((el) => el.innerHTML.includes('cookiesFile'));
    expect(authSelect).toBeTruthy();
    expect(authSelect!.innerHTML).not.toContain('browserSync');
    fireEvent.change(authSelect!, { target: { value: 'cookiesFile' } });

    const textarea = await screen.findByPlaceholderText(/sessionid=xxx/);
    fireEvent.change(textarea, { target: { value: 'sessionid=abc; csrftoken=def;' } });

    const applyBtn = screen.getByRole('button', {
      name: /套用貼上內容|Import Pasted Cookies/,
    });
    fireEvent.click(applyBtn);

    await waitFor(() => {
      expect(importMock).toHaveBeenCalledWith('sessionid=abc; csrftoken=def;', 'threads.com');
      expect(screen.getByText('Threads: 4')).toBeInTheDocument();
    });
  });
});
