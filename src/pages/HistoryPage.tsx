import { useMemo, useState } from 'react';
import { ExternalLink, Film, FolderOpen, History, Music, Trash2 } from 'lucide-react';
import { tauriApi } from '../api/tauri';
import { OmniCard } from '../components/OmniCard';
import { useI18n } from '../i18n';
import type { DownloadMode, DownloadTask } from '../types';
import { formatBytes, parentDirectoryOf } from '../utils/formatters';

interface HistoryPageProps {
  tasks: DownloadTask[];
}

export function HistoryPage({ tasks }: HistoryPageProps) {
  const t = useI18n();
  const [filter, setFilter] = useState<'all' | DownloadMode>('all');

  const completed = useMemo(
    () =>
      tasks
        .filter((item) => item.status === 'completed')
        .filter((item) => (filter === 'all' ? true : item.request.mode === filter)),
    [tasks, filter]
  );

  return (
    <div className="mx-auto w-full max-w-[1120px] space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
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

        {completed.length > 0 ? (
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
                <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-[var(--omni-primary-container)] text-[var(--omni-on-primary-container)]">
                  {item.request.mode === 'audio' ? (
                    <Music className="h-5 w-5" />
                  ) : (
                    <Film className="h-5 w-5" />
                  )}
                </div>
                <div className="min-w-0 flex-1">
                  <div className="truncate text-sm font-bold">{item.request.title}</div>
                  <div className="truncate font-mono text-xs text-[var(--omni-text-muted)]">
                    {item.outputPath ?? item.request.outputDir}
                    {item.totalBytes ? ` · ${formatBytes(item.totalBytes)}` : ''}
                  </div>
                </div>
              </div>

              <div className="flex items-center gap-2">
                {item.outputPath ? (
                  <>
                    <button
                      type="button"
                      onClick={() => void tauriApi.openLocalPath(item.outputPath!)}
                      className="omni-tonal-btn inline-flex items-center gap-1.5 px-2.5 py-1.5 text-xs font-semibold"
                    >
                      <ExternalLink className="h-3.5 w-3.5" />
                      {t.openFile}
                    </button>
                    <button
                      type="button"
                      onClick={() =>
                        void tauriApi.openLocalPath(parentDirectoryOf(item.outputPath!))
                      }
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
