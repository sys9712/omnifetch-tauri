import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { tauriApi } from '../api/tauri';
import App from '../App';

describe('OmniFetch App UI flows', () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    vi.spyOn(tauriApi, 'readClipboardText').mockResolvedValue('');
    vi.spyOn(tauriApi, 'getTasks').mockResolvedValue([]);
    vi.spyOn(tauriApi, 'isDesktopPlatform').mockResolvedValue(true);
    vi.spyOn(tauriApi, 'consumeSharedUrl').mockResolvedValue(null);
    vi.spyOn(tauriApi, 'onTasksUpdated').mockResolvedValue(() => {});
    vi.spyOn(tauriApi, 'onSharedUrl').mockResolvedValue(() => {});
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
      .mockRejectedValueOnce(new Error('Network offline'))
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

    fireEvent.click(retryBtn);

    await waitFor(() => {
      expect(screen.getByPlaceholderText(/貼上 YouTube|Paste video URL/)).toBeInTheDocument();
    });
  });

  it('shows Debug Mode and Cookie Auth in Settings without any Check App Update button', async () => {
    vi.spyOn(tauriApi, 'checkEngineStatus').mockResolvedValue({
      ready: true,
      version: '2026.12.01',
      hasFfmpeg: true,
      error: null,
    });

    render(<App />);

    const settingsBtns = await screen.findAllByRole('button', { name: /設定|Settings/ });
    fireEvent.click(settingsBtns[0]);

    await waitFor(() => {
      expect(screen.getByText(/除錯模式|Debug Mode/)).toBeInTheDocument();
      expect(screen.getByText(/v2\.0\.0 · GNU GPLv3/)).toBeInTheDocument();
    });

    expect(screen.queryByText(/檢查 App 新版本|Check for App Updates/)).not.toBeInTheDocument();
  });
});
