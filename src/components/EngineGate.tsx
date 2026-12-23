import { AlertTriangle, Download, Loader2, RefreshCw } from 'lucide-react';
import { useI18n } from '../i18n';
import { OmniCard } from './OmniCard';

interface EngineGateProps {
  loading: boolean;
  error: string | null;
  onRetry: () => void;
}

export function EngineGate({ loading, error, onRetry }: EngineGateProps) {
  const t = useI18n();

  return (
    <div className="flex min-h-dvh w-full items-center justify-center p-4 pt-[max(1rem,var(--omni-safe-top))] pb-[max(1rem,var(--omni-safe-bottom))]">
      <OmniCard className="w-full max-w-[440px] p-6 text-center">
        <div className="mx-auto mb-4 flex h-14 w-14 items-center justify-center rounded-2xl bg-[var(--omni-primary-container)] text-[var(--omni-primary)]">
          {loading ? (
            <Loader2 className="h-7 w-7 animate-spin" />
          ) : (
            <AlertTriangle className="h-7 w-7 text-amber-500" />
          )}
        </div>

        <h1 className="text-lg font-bold">
          {loading ? t.engineSetupTitle : t.engineRequiredTitle}
        </h1>
        <p className="mt-2 text-sm text-[var(--omni-text-muted)]">
          {loading ? t.engineSetupDesc : t.engineRequiredDesc}
        </p>

        {!loading && error ? (
          <div className="mt-3 rounded-lg bg-red-500/10 p-2.5 text-left font-mono text-xs text-red-500 dark:text-red-400">
            {error}
          </div>
        ) : null}

        {!loading ? (
          <button
            type="button"
            onClick={onRetry}
            className="omni-primary-btn mt-5 inline-flex w-full items-center justify-center gap-2 px-4 py-2.5 text-sm font-semibold transition hover:opacity-90"
          >
            {error ? <RefreshCw className="h-4 w-4" /> : <Download className="h-4 w-4" />}
            {t.engineDownloadRetry}
          </button>
        ) : null}
      </OmniCard>
    </div>
  );
}
