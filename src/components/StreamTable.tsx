import type { FormatOption } from '../types';
import { formatBytes } from '../utils/formatters';
import { CodecBadge } from './CodecBadge';

interface StreamTableProps {
  formats: FormatOption[];
  selectedFormatId: string | null;
  onSelect: (formatId: string | null) => void;
  bestAutoLabel: string;
}

export function StreamTable({
  formats,
  selectedFormatId,
  onSelect,
  bestAutoLabel,
}: StreamTableProps) {
  return (
    <div className="space-y-2">
      {/* Best Auto Row */}
      <button
        type="button"
        onClick={() => onSelect(null)}
        className={`flex w-full items-center justify-between border px-3 py-2.5 text-left transition ${
          selectedFormatId === null
            ? 'border-[var(--omni-primary)] bg-[var(--omni-primary-container)]/50'
            : 'border-[var(--omni-border)] bg-transparent hover:bg-black/5 dark:hover:bg-white/5'
        } omni-control`}
      >
        <div className="flex items-center gap-2.5">
          <span
            className={`h-3.5 w-3.5 rounded-full border-2 ${
              selectedFormatId === null
                ? 'border-[var(--omni-primary)] bg-[var(--omni-primary)]'
                : 'border-slate-400'
            }`}
          />
          <span className="text-sm font-semibold">{bestAutoLabel}</span>
        </div>
        <span className="font-mono text-xs text-[var(--omni-text-muted)]">bestvideo+bestaudio</span>
      </button>

      {/* Desktop >= 500px Aligned Table / Mobile < 500px Two-Line Cards */}
      <div className="hidden overflow-hidden rounded-[var(--omni-control-radius)] border border-[var(--omni-border)] min-[500px]:block">
        <div className="max-h-64 overflow-y-auto">
          <table className="w-full border-collapse text-left text-xs">
            <thead className="sticky top-0 bg-[var(--omni-surface-muted)] text-[var(--omni-text-muted)]">
              <tr>
                <th className="px-3 py-2 font-medium">畫質</th>
                <th className="px-2 py-2 font-medium">編碼</th>
                <th className="px-2 py-2 font-medium">FPS / 封裝</th>
                <th className="px-2 py-2 text-right font-medium">位元率</th>
                <th className="px-3 py-2 text-right font-medium">預估大小</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-[var(--omni-border)]">
              {formats.map((f) => {
                const selected = f.formatId === selectedFormatId;
                return (
                  <tr
                    key={f.formatId}
                    onClick={() => onSelect(f.formatId)}
                    className={`cursor-pointer transition ${
                      selected
                        ? 'bg-[var(--omni-primary-container)]/55'
                        : 'hover:bg-black/5 dark:hover:bg-white/5'
                    }`}
                  >
                    <td className="px-3 py-2 font-mono font-semibold">{f.resolution}</td>
                    <td className="px-2 py-2">
                      <CodecBadge rawCodec={f.vcodec} />
                    </td>
                    <td className="px-2 py-2 font-mono text-[var(--omni-text-muted)]">
                      {f.fps ? `${Math.round(f.fps)}fps · ` : ''}
                      {f.ext.toUpperCase()}
                    </td>
                    <td className="px-2 py-2 text-right font-mono text-[var(--omni-text-muted)]">
                      {f.tbrKbps ? `${Math.round(f.tbrKbps)}k` : '—'}
                    </td>
                    <td className="px-3 py-2 text-right font-mono">
                      {formatBytes(f.filesizeBytes)}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </div>

      <div className="space-y-1.5 min-[500px]:hidden">
        {formats.map((f) => {
          const selected = f.formatId === selectedFormatId;
          return (
            <button
              key={f.formatId}
              type="button"
              onClick={() => onSelect(f.formatId)}
              className={`w-full border p-2.5 text-left transition ${
                selected
                  ? 'border-[var(--omni-primary)] bg-[var(--omni-primary-container)]/50'
                  : 'border-[var(--omni-border)]'
              } omni-control`}
            >
              <div className="flex items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  <span className="font-mono text-sm font-bold">{f.resolution}</span>
                  <CodecBadge rawCodec={f.vcodec} />
                </div>
                <span className="font-mono text-xs font-medium">
                  {formatBytes(f.filesizeBytes)}
                </span>
              </div>
              <div className="mt-1 flex items-center gap-3 font-mono text-[11px] text-[var(--omni-text-muted)]">
                <span>{f.ext.toUpperCase()}</span>
                {f.fps ? <span>{Math.round(f.fps)} fps</span> : null}
                {f.tbrKbps ? <span>{Math.round(f.tbrKbps)} kbps</span> : null}
              </div>
            </button>
          );
        })}
      </div>
    </div>
  );
}
