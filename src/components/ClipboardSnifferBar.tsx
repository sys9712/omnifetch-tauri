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
    <OmniCard className="mb-3 flex flex-col gap-2.5 border-[var(--omni-primary)]/40 px-3.5 py-2.5 sm:flex-row sm:items-center sm:justify-between sm:gap-3">
      {/* 上方（行動版）／左側（桌面版）：剪貼簿圖示、單行不折行標題與連結預覽 */}
      <div className="flex min-w-0 flex-1 items-start gap-2.5 sm:items-center">
        <ClipboardCheck className="mt-0.5 h-4 w-4 shrink-0 text-[var(--omni-primary)] sm:mt-0" />
        <div className="min-w-0 flex-1">
          <div className="truncate text-xs font-semibold whitespace-nowrap text-[var(--omni-primary)]">
            {t.clipboardDetected}
          </div>
          <div className="truncate font-mono text-xs text-[var(--omni-text-muted)]">{url}</div>
        </div>
        {/* 行動版關閉按鈕置於右上角，避免擠壓標題文字 */}
        <button
          type="button"
          onClick={onDismiss}
          aria-label={t.closeBtn}
          className="shrink-0 rounded-lg p-1 text-[var(--omni-text-muted)] hover:bg-black/5 sm:hidden dark:hover:bg-white/10"
        >
          <X className="h-4 w-4" />
        </button>
      </div>

      {/* 下方（行動版等寬雙欄）／右側（桌面版水平並排）：解析與極速直下操作列 */}
      <div className="flex shrink-0 items-center gap-2 sm:gap-1.5">
        <button
          type="button"
          onClick={() => onAnalyze(url)}
          className="omni-tonal-btn inline-flex flex-1 items-center justify-center gap-1.5 px-3 py-2 text-xs font-semibold whitespace-nowrap transition hover:opacity-90 sm:flex-none sm:px-2.5 sm:py-1.5"
        >
          <Search className="h-3.5 w-3.5 shrink-0" />
          {t.clipboardAnalyze}
        </button>
        <button
          type="button"
          onClick={() => onQuickDownload(url)}
          className="omni-primary-btn inline-flex flex-1 items-center justify-center gap-1.5 px-3 py-2 text-xs font-semibold whitespace-nowrap transition hover:opacity-90 sm:flex-none sm:px-2.5 sm:py-1.5"
        >
          <Zap className="h-3.5 w-3.5 shrink-0" />
          {t.clipboardQuickDownload}
        </button>
        <button
          type="button"
          onClick={onDismiss}
          aria-label={t.closeBtn}
          className="hidden shrink-0 rounded-lg p-1 text-[var(--omni-text-muted)] hover:bg-black/5 sm:inline-flex dark:hover:bg-white/10"
        >
          <X className="h-4 w-4" />
        </button>
      </div>
    </OmniCard>
  );
}
