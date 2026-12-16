import { ClipboardCheck, Search, X, Zap } from 'lucide-react';
import { useI18n } from '../i18n';
import { OmniCard } from './OmniCard';

interface ClipboardSnifferBarProps {
  url: string;
  onAnalyze: (url: string) => void;
  onQuickDownload: (url: string) => void;
  onDismiss: () => void;
}

export function ClipboardSnifferBar({
  url,
  onAnalyze,
  onQuickDownload,
  onDismiss,
}: ClipboardSnifferBarProps) {
  const t = useI18n();

  return (
    <OmniCard className="mb-3 flex flex-wrap items-center justify-between gap-2 border-[var(--omni-primary)]/40 px-3.5 py-2.5">
      <div className="flex min-w-0 flex-1 items-center gap-2.5">
        <ClipboardCheck className="h-4 w-4 shrink-0 text-[var(--omni-primary)]" />
        <div className="min-w-0 flex-1">
          <div className="text-xs font-semibold text-[var(--omni-primary)]">
            {t.clipboardDetected}
          </div>
          <div className="truncate font-mono text-xs text-[var(--omni-text-muted)]">{url}</div>
        </div>
      </div>

      <div className="flex items-center gap-1.5">
        <button
          type="button"
          onClick={() => onAnalyze(url)}
          className="omni-tonal-btn inline-flex items-center gap-1 px-2.5 py-1.5 text-xs font-semibold transition hover:opacity-90"
        >
          <Search className="h-3.5 w-3.5" />
          {t.clipboardAnalyze}
        </button>
        <button
          type="button"
          onClick={() => onQuickDownload(url)}
          className="omni-primary-btn inline-flex items-center gap-1 px-2.5 py-1.5 text-xs font-semibold transition hover:opacity-90"
        >
          <Zap className="h-3.5 w-3.5" />
          {t.clipboardQuickDownload}
        </button>
        <button
          type="button"
          onClick={onDismiss}
          aria-label={t.closeBtn}
          className="rounded-lg p-1 text-[var(--omni-text-muted)] hover:bg-black/5 dark:hover:bg-white/10"
        >
          <X className="h-4 w-4" />
        </button>
      </div>
    </OmniCard>
  );
}
