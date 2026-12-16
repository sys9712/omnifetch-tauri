import type { FormatOption, PlaylistEntry } from '../types';

export function formatBytes(bytes?: number | null): string {
  if (!bytes || bytes <= 0) return '—';
  const mb = bytes / (1024 * 1024);
  if (mb >= 1024) {
    return `${(mb / 1024).toFixed(2)} GB`;
  }
  if (mb >= 10) {
    return `${mb.toFixed(1)} MB`;
  }
  return `${mb.toFixed(2)} MB`;
}

export function estimateAudioBytes(
  durationSecs?: number | null,
  bitrateKbps = 192,
  isFlac = false
): number | null {
  if (!durationSecs || durationSecs <= 0) return null;
  const effectiveKbps = isFlac ? 950 : bitrateKbps;
  return Math.round((durationSecs * effectiveKbps * 1000) / 8);
}

export function formatDuration(seconds?: number | null): string {
  if (!seconds || seconds <= 0) return '—';
  const h = Math.floor(seconds / 3600);
  const m = Math.floor((seconds % 3600) / 60);
  const s = Math.floor(seconds % 60);
  const pad = (n: number) => String(n).padStart(2, '0');
  return h > 0 ? `${h}:${pad(m)}:${pad(s)}` : `${m}:${pad(s)}`;
}

export function detectCodecLabel(rawCodec?: string | null): string {
  if (!rawCodec) return '—';
  const lower = rawCodec.toLowerCase();
  if (lower.startsWith('avc1') || lower.includes('h264')) return 'H.264';
  if (lower.startsWith('vp9') || lower.startsWith('vp09')) return 'VP9';
  if (lower.startsWith('av01') || lower.includes('av1')) return 'AV1';
  if (lower.startsWith('hev1') || lower.startsWith('hvc1') || lower.includes('hevc') || lower.includes('h265')) return 'HEVC';
  if (lower.startsWith('mp4a') || lower.includes('aac')) return 'AAC';
  if (lower.includes('opus')) return 'Opus';
  return rawCodec.split('.')[0].toUpperCase();
}

export function isH264Codec(f: FormatOption): boolean {
  const c = (f.vcodec ?? '').toLowerCase();
  return c.startsWith('avc1') || c.includes('h264');
}

export function extractUniqueHttpUrls(text: string): string[] {
  const matches = text.match(/https?:\/\/[^\s]+/gi) ?? [];
  const seen = new Set<string>();
  const out: string[] = [];
  for (const m of matches) {
    const clean = m.trim();
    if (clean && !seen.has(clean)) {
      seen.add(clean);
      out.push(clean);
    }
  }
  return out;
}

export function looksLikeMediaUrl(raw: string): boolean {
  const trimmed = raw.trim();
  if (!/^https?:\/\/[^\s]+$/i.test(trimmed)) return false;
  try {
    const u = new URL(trimmed);
    const host = u.hostname.toLowerCase();
    const knownHosts = [
      'youtube.com',
      'youtu.be',
      'threads.com',
      'threads.net',
      'instagram.com',
      'tiktok.com',
      'x.com',
      'twitter.com',
      'bilibili.com',
      'b23.tv',
      'facebook.com',
      'fb.watch',
      'vimeo.com',
      'twitch.tv',
      'nicovideo.jp',
      'soundcloud.com',
    ];
    return knownHosts.some((d) => host === d || host.endsWith(`.${d}`));
  } catch {
    return false;
  }
}

export function filterPlaylistEntries(
  entries: PlaylistEntry[],
  keyword: string
): PlaylistEntry[] {
  const q = keyword.trim().toLowerCase();
  if (!q) return entries;
  return entries.filter(
    (e) =>
      e.title.toLowerCase().includes(q) ||
      (e.uploader ?? '').toLowerCase().includes(q)
  );
}

export function selectLatestNIds(entries: PlaylistEntry[], count: number): string[] {
  return entries.slice(0, Math.max(0, count)).map((e) => e.id);
}

export function parentDirectoryOf(filePath: string): string {
  const sepIdx = Math.max(filePath.lastIndexOf('/'), filePath.lastIndexOf('\\'));
  if (sepIdx <= 0) return filePath;
  return filePath.slice(0, sepIdx);
}
