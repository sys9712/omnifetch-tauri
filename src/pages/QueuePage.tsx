import { useState } from 'react';
import { Inbox, Pause, Play, RotateCw, Terminal, Trash2, X } from 'lucide-react';
import { tauriApi } from '../api/tauri';
import { OmniCard } from '../components/OmniCard';
import { useI18n } from '../i18n';
import type { DownloadStatus, DownloadTask } from '../types';
import { formatBytes } from '../utils/formatters';

interface QueuePageProps {
  tasks: DownloadTask[];
}

export function QueuePage({ tasks }: QueuePageProps) {
  const t = useI18n();
  const [expandedLogIds, setExpandedLogIds] = useState<Record<string, boolean>>({});

  const activeTasks = tasks.filter((item) => item.status !== 'completed');

  const statusLabel = (s: DownloadStatus): string => {
    switch (s) {
      case 'queued':
        return t.statusQueued;
      case 'fetching':
        return t.statusFetching;
      case 'downloading':
        return t.statusDownloading;
      case 'postProcessing':
        return t.statusPostProcessing;
      case 'paused':
        return t.statusPaused;
      case 'completed':
        return t.statusCompleted;
      case 'failed':
        return t.statusFailed;
      case 'canceled':
        return t.statusCanceled;
    }
  };

  if (activeTasks.length === 0) {
    return (
      <div className="mx-auto w-full max-w-[1120px] py-16 text-center">
        <Inbox className="mx-auto h-12 w-12 text-[var(--omni-text-muted)] opacity-50" />
        <p className="mt-3 text-sm text-[var(--omni-text-muted)]">{t.emptyQueue}</p>
      </div>
    );
  }

  const hasRemovable = activeTasks.some(
    (item) => item.status === 'failed' || item.status === 'canceled'
  );

  return (
    <div className="mx-auto w-full max-w-[1120px] space-y-3">
      {hasRemovable ? (
        <div className="flex justify-end">
          <button
            type="button"
            onClick={() => void tauriApi.clearFinishedQueue()}
            className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--omni-border)] bg-[var(--omni-surface)] px-3 py-1.5 text-xs font-semibold text-red-500 hover:bg-red-500/10"
          >
            <Trash2 className="h-3.5 w-3.5" />
            {t.clearFinishedQueue}
          </button>
        </div>
      ) : null}
      {activeTasks.map((task) => {
        const pct = Math.round(task.progress * 100);
        const showLog = !!expandedLogIds[task.id];
        const canPause =
          task.status === 'queued' ||
          task.status === 'fetching' ||
          task.status === 'downloading';
        const canResume =
          task.status === 'paused' ||
          task.status === 'failed' ||
          task.status === 'canceled';

        return (
          <OmniCard key={task.id} className="space-y-2.5 p-4">
            <div className="flex flex-wrap items-start justify-between gap-2">
              <div className="min-w-0 flex-1">
                <div className="truncate text-sm font-bold">{task.request.title}</div>
                <div className="mt-0.5 flex flex-wrap items-center gap-2 font-mono text-xs text-[var(--omni-text-muted)]">
                  <span className="rounded bg-[var(--omni-primary-container)] px-1.5 py-0.5 font-semibold text-[var(--omni-on-primary-container)]">
                    {statusLabel(task.status)}
                  </span>
                  <span>{pct}%</span>
                  {task.downloadedBytes || task.totalBytes ? (
                    <span>
                      {formatBytes(task.downloadedBytes)} / {formatBytes(task.totalBytes)}
                    </span>
                  ) : null}
                  {task.speedText ? <span>{task.speedText}</span> : null}
                  {task.etaText ? <span>ETA {task.etaText}</span> : null}
                </div>
              </div>

              <div className="flex items-center gap-1">
                {canPause ? (
                  <button
                    type="button"
                    onClick={() => void tauriApi.pauseTask(task.id)}
                    title={t.pauseBtn}
                    className="rounded-lg p-1.5 hover:bg-black/5 dark:hover:bg-white/10"
                  >
                    <Pause className="h-4 w-4" />
                  </button>
                ) : null}
                {canResume ? (
                  <button
                    type="button"
                    onClick={() => void tauriApi.resumeTask(task.id)}
                    title={task.status === 'failed' ? t.retryBtn : t.resumeBtn}
                    className="rounded-lg p-1.5 text-[var(--omni-primary)] hover:bg-black/5 dark:hover:bg-white/10"
                  >
                    {task.status === 'failed' ? (
                      <RotateCw className="h-4 w-4" />
                    ) : (
                      <Play className="h-4 w-4" />
                    )}
                  </button>
                ) : null}
                {task.status !== 'canceled' ? (
                  <button
                    type="button"
                    onClick={() => void tauriApi.cancelTask(task.id)}
                    title={t.cancelBtn}
                    className="rounded-lg p-1.5 hover:bg-black/5 dark:hover:bg-white/10"
                  >
                    <X className="h-4 w-4" />
                  </button>
                ) : null}
                <button
                  type="button"
                  onClick={() => void tauriApi.removeTask(task.id)}
                  title={t.removeBtn}
                  className="rounded-lg p-1.5 text-red-500 hover:bg-red-500/10"
                >
                  <Trash2 className="h-4 w-4" />
                </button>
                <button
                  type="button"
                  onClick={() =>
                    setExpandedLogIds((prev) => ({ ...prev, [task.id]: !prev[task.id] }))
                  }
                  className="ml-1 inline-flex items-center gap-1 rounded-lg border border-[var(--omni-border)] px-2 py-1 text-xs font-medium"
                >
                  <Terminal className="h-3.5 w-3.5" />
                  {t.toggleLogBtn}
                </button>
              </div>
            </div>

            <div className="h-2 w-full overflow-hidden rounded-full bg-[var(--omni-surface-muted)]">
              <div
                className="h-full rounded-full bg-[var(--omni-primary)] transition-all duration-200"
                style={{ width: `${Math.min(100, Math.max(0, pct))}%` }}
              />
            </div>

            {task.status === 'failed' && task.errorCode ? (
              <div className="rounded-lg bg-red-500/10 px-3 py-2 text-xs text-red-600 dark:text-red-300">
                {task.errorCode === 'unknown' && task.errorDetail
                  ? `${t.errors.unknown}: ${task.errorDetail}`
                  : t.errors[task.errorCode]}
              </div>
            ) : null}

            {showLog ? (
              <pre className="max-h-48 overflow-y-auto rounded-lg bg-[#0F172A] p-3 font-mono text-[11px] leading-relaxed text-[#94A3B8]">
                {task.logs.length > 0 ? task.logs.join('\n') : '(no logs yet)'}
              </pre>
            ) : null}
          </OmniCard>
        );
      })}
    </div>
  );
}
