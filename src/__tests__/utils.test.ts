import { describe, expect, it } from 'vitest';
import {
  detectCodecLabel,
  estimateAudioBytes,
  extractUniqueHttpUrls,
  filterPlaylistEntries,
  looksLikeMediaUrl,
  selectLatestNIds,
} from '../utils/formatters';

describe('formatters utilities', () => {
  it('estimates audio file size from duration and kbps', () => {
    // 100s at 192 kbps = 2,400,000 bytes
    expect(estimateAudioBytes(100, 192, false)).toBe(2_400_000);
    expect(estimateAudioBytes(100, 192, true)).toBe(11_875_000);
  });

  it('extracts unique http URLs and identifies supported media platforms', () => {
    const urls = extractUniqueHttpUrls(
      'https://www.threads.com/@u/post/123\nhttps://www.threads.com/@u/post/123\nhttps://youtu.be/abc'
    );
    expect(urls).toEqual([
      'https://www.threads.com/@u/post/123',
      'https://youtu.be/abc',
    ]);
    expect(looksLikeMediaUrl('https://www.threads.com/@kumamoto_kh/post/DgzYrXLnczQ?xmt=1')).toBe(
      true
    );
    expect(looksLikeMediaUrl('https://docs.python.org/3/')).toBe(false);
  });

  it('filters playlist entries by keyword and selects latest N', () => {
    const entries = [
      { id: '1', url: 'u1', title: 'Rust Async Deep Dive', uploader: 'Dev' },
      { id: '2', url: 'u2', title: 'Cooking Vlog', uploader: 'Chef' },
      { id: '3', url: 'u3', title: 'Tauri v2 Guide', uploader: 'Dev' },
    ];
    expect(filterPlaylistEntries(entries, 'tauri').map((e) => e.id)).toEqual(['3']);
    expect(selectLatestNIds(entries, 2)).toEqual(['1', '2']);
  });

  it('maps codec strings to readable labels', () => {
    expect(detectCodecLabel('avc1.640028')).toBe('H.264');
    expect(detectCodecLabel('vp09.00.10.08')).toBe('VP9');
    expect(detectCodecLabel('av01.0.04M.08')).toBe('AV1');
  });
});
