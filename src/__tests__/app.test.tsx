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
      expect(syncMock).toHaveBeenCalledWith('firefox');
      expect(screen.getByText('Threads: 3')).toBeInTheDocument();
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
});
