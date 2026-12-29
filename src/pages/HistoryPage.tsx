import { useMemo, useState } from 'react';
import {
  Copy,
  Film,
  FolderOpen,
  History,
  Music,
  Play,
  RotateCw,
  Search,
  Trash2,
  X,
} from 'lucide-react';
import { tauriApi } from '../api/tauri';
import { OmniCard } from '../components/OmniCard';
import { useI18n } from '../i18n';
import type { DownloadMode, DownloadTask } from '../types';
import { formatBytes, parentDirectoryOf } from '../utils/formatters';

interface HistoryPageProps {
  tasks: DownloadTask[];
  /** 點擊「重新解析」時導回探索頁並載入原始網址 */
  onReanalyze?: (url: string) => void;
  /** 顯示操作結果輕提示（例如複製成功） */
  onToast?: (msg: string) => void;
}

/**
 * 已完成下載歷史紀錄頁面：
 * - 支援依全部／影片／音訊切換篩選，並支援標題、網址與輸出路徑關鍵字搜尋。
 * - 提供複製原連結、重新解析、以播放圖示開啟檔案與開啟所在資料夾操作。
 */
export function HistoryPage({ tasks, onReanalyze, onToast }: HistoryPageProps) {
  const t = useI18n();
  const [filter, setFilter] = useState<'all' | DownloadMode>('all');
  const [query, setQuery] = useState('');

  const allCompleted = useMemo(
    () => tasks.filter((item) => item.status === 'completed'),
    [tasks]
  );

  const completed = useMemo(() => {
    const q = query.trim().toLowerCase();
    return allCompleted
      .filter((item) => (filter === 'all' ? true : item.request.mode === filter))
      .filter((item) => {
        if (!q) return true;
        return (
          item.request.title.toLowerCase().includes(q) ||
          item.request.url.toLowerCase().includes(q) ||
          (item.outputPath ?? item.request.outputDir).toLowerCase().includes(q)
        );
      });
  }, [allCompleted, filter, query]);

  const handleCopyUrl = async (url: string) => {
    await tauriApi.writeClipboardText(url);
    onToast?.(t.historyCopiedUrl);
  };

  const handleOpenPath = async (path: string) => {
    try {
      await tauriApi.openLocalPath(path);
    } catch (err) {
      onToast?.(err instanceof Error ? err.message : String(err));
    }
  };

  return (
    <div className="mx-auto w-full max-w-[1120px] space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap items-center gap-2">
          <div className="inline-flex rounded-[var(--omni-control-radius)] border border-[var(--omni-border)] bg-[var(--omni-surface-muted)] p-0.5">
            {(['all', 'video', 'audio'] as const).map((f) => (
              <button
                key={f}
                type="button"
                onClick={() => setFilter(f)}
                className={`rounded-[calc(var(--omni-control-radius)-2px)] px-3 py-1.5 text-xs font-semibold ${
                  filter === f
                    ? 'bg-[var(--omni-primary)] text-[var(--omni-on-primary)]'
                    : 'text-[var(--omni-text-muted)]'
                }`}
              >
                {f === 'all' ? t.filterAll : f === 'video' ? t.filterVideo : t.filterAudio}
              </button>
            ))}
          </div>

          {/* 關鍵字搜尋列 */}
          <div className="relative flex items-center">
            <Search className="pointer-events-none absolute left-2.5 h-3.5 w-3.5 text-[var(--omni-text-muted)]" />
            <input
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={t.historySearchPlaceholder}
              className="omni-control w-52 border border-[var(--omni-border)] bg-[var(--omni-surface-solid)] py-1.5 pr-7 pl-8 text-xs outline-none focus:border-[var(--omni-primary)] sm:w-64"
            />
            {query ? (
              <button
                type="button"
                aria-label="Clear search"
                onClick={() => setQuery('')}
                className="absolute right-2 text-[var(--omni-text-muted)] hover:text-[var(--omni-primary)]"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            ) : null}
          </div>
        </div>

        {allCompleted.length > 0 ? (
          <button
            type="button"
            onClick={() => void tauriApi.clearHistory()}
            className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--omni-border)] px-3 py-1.5 text-xs font-semibold text-red-500 hover:bg-red-500/10"
          >
            <Trash2 className="h-3.5 w-3.5" />
            {t.clearHistory}
          </button>
        ) : null}
      </div>

      {completed.length === 0 ? (
        <div className="py-16 text-center">
          <History className="mx-auto h-12 w-12 text-[var(--omni-text-muted)] opacity-50" />
          <p className="mt-3 text-sm text-[var(--omni-text-muted)]">{t.emptyHistory}</p>
        </div>
      ) : (
        <div className="space-y-2.5">
          {completed.map((item) => (
            <OmniCard
              key={item.id}
              className="flex flex-wrap items-center justify-between gap-3 p-3.5"
            >
              <div className="flex min-w-0 flex-1 items-center gap-3">
                <HistoryThumbnail
                  src={item.request.thumbnailUrl}
                  alt={item.request.title}
                  mode={item.request.mode}
                />
                <div className="min-w-0 flex-1">
                  <div className="truncate text-sm font-bold">{item.request.title}</div>
                  <div className="truncate font-mono text-xs text-[var(--omni-text-muted)]">
                    {item.outputPath ?? item.request.outputDir}
                    {item.totalBytes ? ` · ${formatBytes(item.totalBytes)}` : ''}
                  </div>
                </div>
              </div>

              <div className="flex flex-wrap items-center gap-2">
                <button
                  type="button"
                  onClick={() => void handleCopyUrl(item.request.url)}
                  className="omni-control inline-flex items-center gap-1.5 border border-[var(--omni-border)] px-2.5 py-1.5 text-xs font-semibold hover:bg-black/5 dark:hover:bg-white/10"
                >
                  <Copy className="h-3.5 w-3.5" />
                  {t.historyCopyUrl}
                </button>
                {onReanalyze ? (
                  <button
                    type="button"
                    onClick={() => onReanalyze(item.request.url)}
                    className="omni-control inline-flex items-center gap-1.5 border border-[var(--omni-border)] px-2.5 py-1.5 text-xs font-semibold hover:bg-black/5 dark:hover:bg-white/10"
                  >
                    <RotateCw className="h-3.5 w-3.5" />
                    {t.historyReanalyze}
                  </button>
                ) : null}
                {item.outputPath ? (
                  <>
                    <button
                      type="button"
                      onClick={() => void handleOpenPath(item.outputPath!)}
                      className="omni-tonal-btn inline-flex items-center gap-1.5 px-2.5 py-1.5 text-xs font-semibold"
                    >
                      <Play className="h-3.5 w-3.5 fill-current" />
                      {t.openFile}
                    </button>
                    <button
                      type="button"
                      onClick={() => void handleOpenPath(parentDirectoryOf(item.outputPath!))}
                      className="omni-control inline-flex items-center gap-1.5 border border-[var(--omni-border)] px-2.5 py-1.5 text-xs font-semibold"
                    >
                      <FolderOpen className="h-3.5 w-3.5" />
                      {t.openFolder}
                    </button>
                  </>
                ) : null}
              </div>
            </OmniCard>
          ))}
        </div>
      )}
    </div>
  );
}

/**
 * 歷史紀錄縮圖元件：優先載入原始縮圖（關閉 Referer 避免社群 CDN 擋圖），
 * 若無縮圖或載入失敗則自動退回影片／音訊圖示佔位。
 */
function HistoryThumbnail({
  src,
  alt,
  mode,
}: {
  src: string | null | undefined;
  alt: string;
  mode: DownloadMode;
}) {
  const [failed, setFailed] = useState(false);

  if (src && !failed) {
    return (
      <img
        src={src}
        alt={alt}
        referrerPolicy="no-referrer"
        onError={() => setFailed(true)}
        className="h-12 w-20 shrink-0 rounded-xl object-cover bg-[var(--omni-surface-muted)]"
      />
    );
  }

  return (
    <div className="flex h-12 w-20 shrink-0 items-center justify-center rounded-xl bg-[var(--omni-primary-container)] text-[var(--omni-on-primary-container)]">
      {mode === 'audio' ? <Music className="h-5 w-5" /> : <Film className="h-5 w-5" />}
    </div>
  );
}
