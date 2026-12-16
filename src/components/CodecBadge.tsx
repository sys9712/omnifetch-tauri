import { detectCodecLabel } from '../utils/formatters';

const CODEC_CLASSES: Record<string, string> = {
  'H.264': 'bg-[#DBEAFE] text-[#1D4ED8] dark:bg-[#1E3A5F] dark:text-[#93C5FD]',
  VP9: 'bg-[#EDE9FE] text-[#6D28D9] dark:bg-[#3B1F5E] dark:text-[#C4B5FD]',
  AV1: 'bg-[#DCFCE7] text-[#15803D] dark:bg-[#14422B] dark:text-[#86EFAC]',
  HEVC: 'bg-[#FFEDD5] text-[#C2410C] dark:bg-[#4A2511] dark:text-[#FDBA74]',
  Opus: 'bg-[#CCFBF1] text-[#0F766E] dark:bg-[#134E4A] dark:text-[#5EEAD4]',
  AAC: 'bg-[#FEF3C7] text-[#B45309] dark:bg-[#4C2B08] dark:text-[#FCD34D]',
};

export function CodecBadge({ rawCodec }: { rawCodec?: string | null }) {
  const label = detectCodecLabel(rawCodec);
  const tone =
    CODEC_CLASSES[label] ??
    'bg-slate-200/80 text-slate-700 dark:bg-slate-800 dark:text-slate-300';

  return (
    <span
      className={`inline-flex items-center rounded px-1.5 py-0.5 font-mono text-[11px] font-semibold tracking-tight ${tone}`}
    >
      {label}
    </span>
  );
}
