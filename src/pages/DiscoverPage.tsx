import { useEffect, useMemo, useState } from 'react';
import {
  AlertCircle,
  ChevronDown,
  ChevronUp,
  ClipboardPaste,
  Copy,
  Download,
  Film,
  Link2,
  ListChecks,
  Loader2,
  Music,
  Search,
  Scissors,
  ShieldAlert,
  Sparkles,
  X,
  Zap,
} from 'lucide-react';
import { parseEngineError, tauriApi } from '../api/tauri';
import { OmniCard } from '../components/OmniCard';
import { StreamTable } from '../components/StreamTable';
import { useI18n } from '../i18n';
import type {
  AppErrorCode,
  AppSettings,
  AudioFormat,
  AudioStrategy,
  DownloadMode,
  DownloadRequest,
  FilenameTemplate,
  MediaInfo,
  SponsorBlockCategory,
  VideoContainer,
} from '../types';
import {
  estimateAudioBytes,
  extractUniqueHttpUrls,
  filterPlaylistEntries,
  formatBytes,
  formatDuration,
  isH264Codec,
  selectLatestNIds,
} from '../utils/formatters';

interface DiscoverPageProps {
  settings: AppSettings;
  pendingUrl: string | null;
  pendingQuickDownloadUrl: string | null;
  onConsumePendingUrl: () => void;
  onConsumePendingQuickUrl: () => void;
  onEnqueued: (count: number) => void;
  onUpdateSettings?: (next: AppSettings) => Promise<void>;
  onToast: (msg: string) => void;
}

const SPONSOR_CATS: SponsorBlockCategory[] = [
  'sponsor',
  'intro',
  'outro',
  'selfPromo',
  'interaction',
];

const BITRATES = [64, 128, 192, 256, 320];

export function DiscoverPage({
  settings,
  pendingUrl,
  pendingQuickDownloadUrl,
  onConsumePendingUrl,
  onConsumePendingQuickUrl,
  onEnqueued,
  onUpdateSettings,
  onToast,
}: DiscoverPageProps) {
  const t = useI18n();

  const [isBatchMode, setIsBatchMode] = useState(false);
  const [quickDirectMode, setQuickDirectMode] = useState(false);
  const [urlInput, setUrlInput] = useState('');
  const [batchInput, setBatchInput] = useState('');

  const [analyzing, setAnalyzing] = useState(false);
  const [mediaInfo, setMediaInfo] = useState<MediaInfo | null>(null);
  const [thumbFailed, setThumbFailed] = useState(false);
  const [errorCode, setErrorCode] = useState<AppErrorCode | null>(null);
  const [errorDetail, setErrorDetail] = useState<string | null>(null);

  useEffect(() => {
    setThumbFailed(false);
  }, [mediaInfo?.thumbnailUrl]);

  const [mode, setMode] = useState<DownloadMode>(settings.preferredDownloadMode);
  const [h264Only, setH264Only] = useState<boolean>(settings.preferredH264Only);
  const [selectedVideoFormatId, setSelectedVideoFormatId] = useState<string | null>(null);
  const [selectedAudioFormatId, setSelectedAudioFormatId] = useState<string | null>(null);
  const [audioStrategy, setAudioStrategy] = useState<AudioStrategy>(settings.preferredAudioStrategy);
  const [audioBitrateKbps, setAudioBitrateKbps] = useState<number>(
    settings.preferredAudioBitrateKbps
  );
  const [videoContainer, setVideoContainer] = useState<VideoContainer>(settings.defaultVideoContainer);
  const [audioFormat, setAudioFormat] = useState<AudioFormat>(settings.defaultAudioFormat);
  const [filenameTemplate, setFilenameTemplate] = useState<FilenameTemplate>(settings.filenameTemplate);
  // 允許重複下載選項（預設勾選，即 skipDuplicates = false）
  const [allowDuplicate, setAllowDuplicate] = useState<boolean>(!settings.skipDuplicates);

  const [embedThumbnail, setEmbedThumbnail] = useState(true);
  const [embedMetadata, setEmbedMetadata] = useState(true);
  const [showAdvanced, setShowAdvanced] = useState(false);
  const [selectedSubLangs, setSelectedSubLangs] = useState<string[]>([]);
  const [embedSubtitles, setEmbedSubtitles] = useState(false);
  const [clipStart, setClipStart] = useState('');
  const [clipEnd, setClipEnd] = useState('');
  const [sponsorCats, setSponsorCats] = useState<SponsorBlockCategory[]>([]);
  const [splitChapters, setSplitChapters] = useState(false);

  const [playlistSearch, setPlaylistSearch] = useState('');
  const [selectedPlaylistIds, setSelectedPlaylistIds] = useState<string[]>([]);

  useEffect(() => {
    setVideoContainer(settings.defaultVideoContainer);
    setAudioFormat(settings.defaultAudioFormat);
    setFilenameTemplate(settings.filenameTemplate);
    setAllowDuplicate(!settings.skipDuplicates);
    setMode(settings.preferredDownloadMode);
    setAudioStrategy(settings.preferredAudioStrategy);
    setAudioBitrateKbps(settings.preferredAudioBitrateKbps);
    setH264Only(settings.preferredH264Only);
  }, [
    settings.defaultVideoContainer,
    settings.defaultAudioFormat,
    settings.filenameTemplate,
    settings.skipDuplicates,
    settings.preferredDownloadMode,
    settings.preferredAudioStrategy,
    settings.preferredAudioBitrateKbps,
    settings.preferredH264Only,
  ]);

  /** 持久化使用者於探索頁調整的下載模式與格式偏好，下次開啟免重複設定 */
  const persistPref = (partial: Partial<AppSettings>) => {
    if (onUpdateSettings) {
      void onUpdateSettings({ ...settings, ...partial });
    }
  };

  const buildBaseRequest = (url: string, title: string, overrides?: Partial<DownloadRequest>): DownloadRequest => ({
    url,
    title,
    thumbnailUrl: overrides?.thumbnailUrl ?? mediaInfo?.thumbnailUrl ?? null,
    mode: overrides?.mode ?? mode,
    outputDir: settings.downloadDir,
    formatId: overrides?.formatId ?? (mode === 'video' ? selectedVideoFormatId : null),
    audioFormatId: overrides?.audioFormatId ?? selectedAudioFormatId,
    audioStrategy: overrides?.audioStrategy ?? audioStrategy,
    audioBitrateKbps: overrides?.audioBitrateKbps ?? audioBitrateKbps,
    videoContainer: overrides?.videoContainer ?? videoContainer,
    audioFormat: overrides?.audioFormat ?? audioFormat,
    embedThumbnail: overrides?.embedThumbnail ?? embedThumbnail,
    embedMetadata: overrides?.embedMetadata ?? embedMetadata,
    subtitleLangs: overrides?.subtitleLangs ?? selectedSubLangs,
    embedSubtitles: overrides?.embedSubtitles ?? embedSubtitles,
    clipStart: clipStart.trim() || null,
    clipEnd: clipEnd.trim() || null,
    filenameTemplate,
    folderOrgMode: settings.folderOrgMode,
    concurrentFragments: settings.concurrentFragments,
    rateLimit: settings.rateLimit.trim() || null,
    skipDuplicates: !allowDuplicate,
    sponsorBlockCategories: sponsorCats,
    splitChapters,
    cookiesFile: null,
    cookiesFromBrowser: null,
    proxyUrl: null,
  });

  const handleAnalyze = async (overrideUrl?: string) => {
    const raw = (overrideUrl ?? urlInput).trim();
    if (overrideUrl) {
      setIsBatchMode(false);
      setUrlInput(raw);
    }

    if (!/^https?:\/\/[^\s]+$/i.test(raw)) {
      setErrorCode('invalidUrl');
      setErrorDetail(null);
      setMediaInfo(null);
      return;
    }

    setAnalyzing(true);
    setErrorCode(null);
    setErrorDetail(null);
    setMediaInfo(null);

    try {
      const info = await tauriApi.fetchMetadata(raw);
      setMediaInfo(info);
      setSelectedVideoFormatId(null);
      setSelectedAudioFormatId(
        info.audioFormats.length > 0 ? info.audioFormats[0].formatId : null
      );
      setSelectedSubLangs([]);
      setPlaylistSearch('');
      setSelectedPlaylistIds(info.entries.map((e) => e.id));
    } catch (err) {
      const parsed = parseEngineError(err);
      setErrorCode(parsed.code);
      setErrorDetail(parsed.rawMessage);
    } finally {
      setAnalyzing(false);
    }
  };

  const handleQuickEnqueueSingle = async (targetUrl?: string) => {
    const raw = (targetUrl ?? urlInput).trim();
    if (!/^https?:\/\/[^\s]+$/i.test(raw)) {
      setErrorCode('invalidUrl');
      return;
    }
    setErrorCode(null);
    setErrorDetail(null);
    await tauriApi.enqueueDownloads([
      buildBaseRequest(raw, raw, { formatId: null, audioFormatId: null }),
    ]);
    onEnqueued(1);
  };

  useEffect(() => {
    if (pendingUrl) {
      const u = pendingUrl;
      onConsumePendingUrl();
      void handleAnalyze(u);
    }
  }, [pendingUrl]);

  useEffect(() => {
    if (pendingQuickDownloadUrl) {
      const u = pendingQuickDownloadUrl;
      onConsumePendingQuickUrl();
      setUrlInput(u);
      void handleQuickEnqueueSingle(u);
    }
  }, [pendingQuickDownloadUrl]);

  const handlePaste = async () => {
    const text = (await tauriApi.readClipboardText()).trim();
    if (!text) return;
    if (isBatchMode) {
      setBatchInput((prev) => (prev.trim() ? `${prev.trim()}\n${text}` : text));
    } else {
      setUrlInput(text);
    }
  };

  const batchUrls = useMemo(() => extractUniqueHttpUrls(batchInput), [batchInput]);

  const filteredFormats = useMemo(() => {
    if (!mediaInfo) return [];
    return h264Only ? mediaInfo.videoFormats.filter(isH264Codec) : mediaInfo.videoFormats;
  }, [mediaInfo, h264Only]);

  const filteredPlaylist = useMemo(() => {
    if (!mediaInfo) return [];
    return filterPlaylistEntries(mediaInfo.entries, playlistSearch);
  }, [mediaInfo, playlistSearch]);

  const estimatedAudioSize = useMemo(() => {
    if (!mediaInfo) return null;
    if (audioStrategy === 'originalStream') {
      const match = mediaInfo.audioFormats.find((a) => a.formatId === selectedAudioFormatId);
      if (match?.filesizeBytes) return match.filesizeBytes;
      if (match?.abrKbps) {
        return estimateAudioBytes(mediaInfo.durationSecs, Math.round(match.abrKbps), false);
      }
      return null;
    }
    return estimateAudioBytes(
      mediaInfo.durationSecs,
      audioBitrateKbps,
      audioFormat === 'flac'
    );
  }, [mediaInfo, audioStrategy, selectedAudioFormatId, audioBitrateKbps, audioFormat]);

  const handleSubmitBatch = async () => {
    if (batchUrls.length === 0) return;
    setErrorCode(null);
    setErrorDetail(null);
    const reqs = batchUrls.map((u) => buildBaseRequest(u, u, { formatId: null, audioFormatId: null }));
    await tauriApi.enqueueDownloads(reqs);
    onEnqueued(reqs.length);
  };

  const handleSubmitSingle = async () => {
    if (!mediaInfo) return;
    setErrorCode(null);
    setErrorDetail(null);
    await tauriApi.enqueueDownloads([buildBaseRequest(mediaInfo.url, mediaInfo.title)]);
    onEnqueued(1);
  };

  const handleSubmitPreset = async (presetMode: DownloadMode) => {
    if (!mediaInfo) return;
    setErrorCode(null);
    setErrorDetail(null);
    await tauriApi.enqueueDownloads([
      buildBaseRequest(mediaInfo.url, mediaInfo.title, {
        mode: presetMode,
        videoContainer: 'mp4',
        audioStrategy: 'transcode',
        audioFormat: 'mp3',
        audioBitrateKbps: 320,
        formatId: null,
        audioFormatId: null,
        embedThumbnail: true,
        embedMetadata: true,
      }),
    ]);
    onEnqueued(1);
  };

  const handleSubmitPlaylist = async () => {
    if (!mediaInfo) return;
    const selected = mediaInfo.entries.filter((e) => selectedPlaylistIds.includes(e.id));
    if (selected.length === 0) return;
    setErrorCode(null);
    setErrorDetail(null);
    const reqs = selected.map((entry) =>
      buildBaseRequest(entry.url, entry.title, {
        thumbnailUrl: entry.thumbnailUrl,
        formatId: null,
        audioFormatId: null,
      })
    );
    await tauriApi.enqueueDownloads(reqs);
    onEnqueued(reqs.length);
  };

  const toggleSponsorCategory = (cat: SponsorBlockCategory) => {
    setSponsorCats((prev) =>
      prev.includes(cat) ? prev.filter((c) => c !== cat) : [...prev, cat]
    );
  };

  const sponsorLabel = (cat: SponsorBlockCategory): string => {
    switch (cat) {
      case 'sponsor':
        return t.sbSponsor;
      case 'intro':
        return t.sbIntro;
      case 'outro':
        return t.sbOutro;
      case 'selfPromo':
        return t.sbSelfPromo;
      case 'interaction':
        return t.sbInteraction;
    }
  };

  return (
    <div className="mx-auto w-full max-w-[1120px] space-y-4">
      {/* Main Input Card */}
      <OmniCard className="p-3.5 sm:p-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="inline-flex rounded-[var(--omni-control-radius)] border border-[var(--omni-border)] bg-[var(--omni-surface-muted)] p-0.5">
            <button
              type="button"
              onClick={() => setIsBatchMode(false)}
              className={`rounded-[calc(var(--omni-control-radius)-2px)] px-3 py-1.5 text-xs font-semibold transition ${
                !isBatchMode
                  ? 'bg-[var(--omni-primary)] text-[var(--omni-on-primary)]'
                  : 'text-[var(--omni-text-muted)]'
              }`}
            >
              {t.singleMode}
            </button>
            <button
              type="button"
              onClick={() => setIsBatchMode(true)}
              className={`rounded-[calc(var(--omni-control-radius)-2px)] px-3 py-1.5 text-xs font-semibold transition ${
                isBatchMode
                  ? 'bg-[var(--omni-primary)] text-[var(--omni-on-primary)]'
                  : 'text-[var(--omni-text-muted)]'
              }`}
            >
              {t.batchMode}
            </button>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            {/* 允許重複下載選項（預設勾選） */}
            <label className="inline-flex cursor-pointer items-center gap-1.5 rounded-full border border-[var(--omni-border)] px-2.5 py-1 text-xs font-medium">
              <input
                type="checkbox"
                checked={allowDuplicate}
                onChange={(e) => setAllowDuplicate(e.target.checked)}
                className="accent-[var(--omni-primary)]"
              />
              <span>{t.allowDuplicateLabel}</span>
            </label>

            {!isBatchMode ? (
              <label className="inline-flex cursor-pointer items-center gap-1.5 rounded-full border border-[var(--omni-border)] px-2.5 py-1 text-xs font-medium">
                <input
                  type="checkbox"
                  checked={quickDirectMode}
                  onChange={(e) => setQuickDirectMode(e.target.checked)}
                  className="accent-[var(--omni-primary)]"
                />
                <Zap className="h-3.5 w-3.5 text-amber-500" />
                <span>{t.quickModeLabel}</span>
              </label>
            ) : null}

            <button
              type="button"
              onClick={handlePaste}
              title={t.pasteBtn}
              className="omni-control inline-flex items-center gap-1.5 border border-[var(--omni-border)] px-2.5 py-1.5 text-xs font-semibold hover:bg-black/5 dark:hover:bg-white/10"
            >
              <ClipboardPaste className="h-3.5 w-3.5" />
              {t.pasteBtn}
            </button>
          </div>
        </div>

        <div className="mt-3">
          {!isBatchMode ? (
            <div className="flex flex-col gap-2 sm:flex-row">
              <div className="relative flex-1">
                <Link2 className="pointer-events-none absolute top-1/2 left-3 h-4 w-4 -translate-y-1/2 text-[var(--omni-text-muted)]" />
                <input
                  type="url"
                  value={urlInput}
                  onChange={(e) => {
                    setUrlInput(e.target.value);
                    if (errorCode) {
                      setErrorCode(null);
                      setErrorDetail(null);
                    }
                  }}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') {
                      if (quickDirectMode) {
                        void handleQuickEnqueueSingle();
                      } else {
                        void handleAnalyze();
                      }
                    }
                  }}
                  placeholder={t.urlInputHint}
                  className="omni-control w-full border border-[var(--omni-border)] bg-[var(--omni-surface-solid)] py-2.5 pr-9 pl-9 font-mono text-sm outline-none focus:border-[var(--omni-primary)]"
                />
                {urlInput ? (
                  <button
                    type="button"
                    onClick={() => setUrlInput('')}
                    className="absolute top-1/2 right-2.5 -translate-y-1/2 rounded p-0.5 text-[var(--omni-text-muted)] hover:bg-black/5"
                  >
                    <X className="h-4 w-4" />
                  </button>
                ) : null}
              </div>

              <button
                type="button"
                disabled={analyzing}
                onClick={() =>
                  quickDirectMode ? void handleQuickEnqueueSingle() : void handleAnalyze()
                }
                className="omni-primary-btn inline-flex items-center justify-center gap-2 px-5 py-2.5 text-sm font-semibold transition hover:opacity-90 disabled:opacity-60"
              >
                {analyzing ? (
                  <Loader2 className="h-4 w-4 animate-spin" />
                ) : quickDirectMode ? (
                  <Zap className="h-4 w-4" />
                ) : (
                  <Search className="h-4 w-4" />
                )}
                {analyzing
                  ? t.analyzingBtn
                  : quickDirectMode
                  ? t.quickDownloadBtn
                  : t.analyzeBtn}
              </button>
            </div>
          ) : (
            <div className="space-y-2.5">
              <textarea
                rows={4}
                value={batchInput}
                onChange={(e) => setBatchInput(e.target.value)}
                placeholder={t.batchInputHint}
                className="omni-control w-full border border-[var(--omni-border)] bg-[var(--omni-surface-solid)] p-3 font-mono text-xs outline-none focus:border-[var(--omni-primary)]"
              />
              <div className="flex flex-wrap items-center justify-between gap-2">
                <span className="font-mono text-xs text-[var(--omni-text-muted)]">
                  {batchUrls.length} URL(s)
                </span>
                <button
                  type="button"
                  disabled={batchUrls.length === 0}
                  onClick={handleSubmitBatch}
                  className="omni-primary-btn inline-flex items-center gap-2 px-4 py-2 text-xs font-semibold disabled:opacity-50"
                >
                  <Download className="h-4 w-4" />
                  {t.startDownload} ({batchUrls.length})
                </button>
              </div>
            </div>
          )}
        </div>
      </OmniCard>

      {/* Error Card with Debug Mode Technical Details */}
      {errorCode ? (
        <div className="rounded-[var(--omni-card-radius)] border border-red-500/35 bg-red-600/15 p-3.5 text-red-900 dark:bg-red-950/60 dark:text-red-100">
          <div className="flex items-start gap-2.5">
            <AlertCircle className="mt-0.5 h-4 w-4 shrink-0 text-red-600 dark:text-red-300" />
            <p className="text-sm font-medium">
              {errorCode === 'unknown' && errorDetail
                ? `${t.errors.unknown}: ${errorDetail}`
                : t.errors[errorCode]}
            </p>
          </div>
          {settings.debugMode && errorDetail ? (
            <div className="mt-2.5 space-y-2">
              <pre className="max-h-36 overflow-auto rounded-lg bg-black/10 p-2.5 font-mono text-[11px] whitespace-pre-wrap dark:bg-black/35">
                {errorDetail}
              </pre>
              <div className="flex justify-end">
                <button
                  type="button"
                  onClick={async () => {
                    const logs = await tauriApi.readDebugLogs();
                    await tauriApi.writeClipboardText(logs.trim() ? logs : errorDetail);
                    onToast(t.debugLogCopied);
                  }}
                  className="inline-flex items-center gap-1.5 rounded-lg bg-red-600/20 px-2.5 py-1 text-xs font-semibold hover:bg-red-600/30"
                >
                  <Copy className="h-3.5 w-3.5" />
                  {t.debugViewLog}
                </button>
              </div>
            </div>
          ) : null}
        </div>
      ) : null}

      {/* Analyzed Result Workspace */}
      {!isBatchMode && mediaInfo ? (
        <div className="grid grid-cols-1 gap-4 min-[900px]:grid-cols-12">
          {/* Left Column: Preview & Quick Presets */}
          <div className="space-y-4 min-[900px]:col-span-5">
            <OmniCard className="overflow-hidden">
              {mediaInfo.thumbnailUrl && !thumbFailed ? (
                <img
                  src={mediaInfo.thumbnailUrl}
                  alt={mediaInfo.title}
                  referrerPolicy="no-referrer"
                  onError={() => setThumbFailed(true)}
                  className="aspect-video w-full object-cover"
                />
              ) : (
                <div className="flex aspect-video w-full items-center justify-center bg-[var(--omni-surface-muted)] text-[var(--omni-text-muted)]">
                  {mode === 'audio' ? <Music className="h-10 w-10 opacity-45" /> : <Film className="h-10 w-10 opacity-45" />}
                </div>
              )}
              <div className="space-y-2.5 p-4">
                <h2 className="text-base font-bold leading-snug">{mediaInfo.title}</h2>
                <div className="flex flex-wrap items-center gap-2 font-mono text-xs text-[var(--omni-text-muted)]">
                  {mediaInfo.extractor ? (
                    <span className="rounded bg-[var(--omni-surface-muted)] px-2 py-0.5 font-semibold">
                      {mediaInfo.extractor}
                    </span>
                  ) : null}
                  {mediaInfo.uploader ? <span>{mediaInfo.uploader}</span> : null}
                  {mediaInfo.durationSecs ? (
                    <span>· {formatDuration(mediaInfo.durationSecs)}</span>
                  ) : null}
                </div>

                {!mediaInfo.isPlaylist ? (
                  <div className="grid grid-cols-2 gap-2 pt-2">
                    <button
                      type="button"
                      onClick={() => void handleSubmitPreset('video')}
                      className="omni-primary-btn inline-flex items-center justify-center gap-1.5 px-3 py-2 text-xs font-semibold hover:opacity-90"
                    >
                      <Film className="h-3.5 w-3.5" />
                      {t.quickPresetVideo}
                    </button>
                    <button
                      type="button"
                      onClick={() => void handleSubmitPreset('audio')}
                      className="omni-tonal-btn inline-flex items-center justify-center gap-1.5 px-3 py-2 text-xs font-semibold hover:opacity-90"
                    >
                      <Music className="h-3.5 w-3.5" />
                      {t.quickPresetAudio}
                    </button>
                  </div>
                ) : null}
              </div>
            </OmniCard>
          </div>

          {/* Right Column: Streams / Audio / Playlist + Power Options */}
          <div className="space-y-4 min-[900px]:col-span-7">
            {mediaInfo.isPlaylist ? (
              <OmniCard className="space-y-3 p-4">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-2 text-sm font-bold">
                    <ListChecks className="h-4 w-4 text-[var(--omni-primary)]" />
                    <span>
                      {selectedPlaylistIds.length} / {mediaInfo.entries.length}
                    </span>
                  </div>
                  <div className="flex flex-wrap gap-1.5">
                    {[5, 10, 20].map((n) => (
                      <button
                        key={n}
                        type="button"
                        onClick={() =>
                          setSelectedPlaylistIds(selectLatestNIds(filteredPlaylist, n))
                        }
                        className="rounded-md border border-[var(--omni-border)] px-2 py-1 text-[11px] font-semibold hover:bg-black/5 dark:hover:bg-white/10"
                      >
                        {n === 5
                          ? t.playlistLatest5
                          : n === 10
                          ? t.playlistLatest10
                          : t.playlistLatest20}
                      </button>
                    ))}
                    <button
                      type="button"
                      onClick={() =>
                        setSelectedPlaylistIds(filteredPlaylist.map((e) => e.id))
                      }
                      className="rounded-md border border-[var(--omni-border)] px-2 py-1 text-[11px] font-semibold"
                    >
                      {t.playlistSelectAll}
                    </button>
                    <button
                      type="button"
                      onClick={() =>
                        setSelectedPlaylistIds(
                          filteredPlaylist
                            .filter((e) => !selectedPlaylistIds.includes(e.id))
                            .map((e) => e.id)
                        )
                      }
                      className="rounded-md border border-[var(--omni-border)] px-2 py-1 text-[11px] font-semibold"
                    >
                      {t.playlistInvert}
                    </button>
                  </div>
                </div>

                <input
                  type="text"
                  value={playlistSearch}
                  onChange={(e) => setPlaylistSearch(e.target.value)}
                  placeholder={t.playlistFilterHint}
                  className="omni-control w-full border border-[var(--omni-border)] bg-[var(--omni-surface-solid)] px-3 py-1.5 text-xs outline-none focus:border-[var(--omni-primary)]"
                />

                <div className="max-h-72 divide-y divide-[var(--omni-border)] overflow-y-auto rounded-lg border border-[var(--omni-border)]">
                  {filteredPlaylist.map((entry, idx) => {
                    const checked = selectedPlaylistIds.includes(entry.id);
                    return (
                      <label
                        key={entry.id}
                        className="flex cursor-pointer items-center gap-2.5 px-3 py-2 text-xs hover:bg-black/5 dark:hover:bg-white/5"
                      >
                        <input
                          type="checkbox"
                          checked={checked}
                          onChange={(e) => {
                            setSelectedPlaylistIds((prev) =>
                              e.target.checked
                                ? [...prev, entry.id]
                                : prev.filter((id) => id !== entry.id)
                            );
                          }}
                          className="accent-[var(--omni-primary)]"
                        />
                        <span className="font-mono text-[var(--omni-text-muted)]">
                          {String(idx + 1).padStart(2, '0')}
                        </span>
                        <span className="min-w-0 flex-1 truncate font-medium">
                          {entry.title}
                        </span>
                        {entry.durationSecs ? (
                          <span className="font-mono text-[var(--omni-text-muted)]">
                            {formatDuration(entry.durationSecs)}
                          </span>
                        ) : null}
                      </label>
                    );
                  })}
                </div>

                <button
                  type="button"
                  disabled={selectedPlaylistIds.length === 0}
                  onClick={() => void handleSubmitPlaylist()}
                  className="omni-primary-btn inline-flex w-full items-center justify-center gap-2 py-2.5 text-sm font-semibold disabled:opacity-50"
                >
                  <Download className="h-4 w-4" />
                  {t.downloadSelectedPlaylist} ({selectedPlaylistIds.length})
                </button>
              </OmniCard>
            ) : (
              <OmniCard className="space-y-4 p-4">
                {/* Mode Tabs */}
                <div className="grid grid-cols-2 gap-2 rounded-[var(--omni-control-radius)] bg-[var(--omni-surface-muted)] p-1">
                  <button
                    type="button"
                    onClick={() => {
                      setMode('video');
                      persistPref({ preferredDownloadMode: 'video' });
                    }}
                    className={`inline-flex items-center justify-center gap-1.5 rounded-[calc(var(--omni-control-radius)-2px)] py-2 text-xs font-semibold ${
                      mode === 'video'
                        ? 'bg-[var(--omni-primary)] text-[var(--omni-on-primary)]'
                        : 'text-[var(--omni-text-muted)]'
                    }`}
                  >
                    <Film className="h-3.5 w-3.5" />
                    {t.modeVideo}
                  </button>
                  <button
                    type="button"
                    onClick={() => {
                      setMode('audio');
                      persistPref({ preferredDownloadMode: 'audio' });
                    }}
                    className={`inline-flex items-center justify-center gap-1.5 rounded-[calc(var(--omni-control-radius)-2px)] py-2 text-xs font-semibold ${
                      mode === 'audio'
                        ? 'bg-[var(--omni-primary)] text-[var(--omni-on-primary)]'
                        : 'text-[var(--omni-text-muted)]'
                    }`}
                  >
                    <Music className="h-3.5 w-3.5" />
                    {t.modeAudio}
                  </button>
                </div>

                {mode === 'video' ? (
                  <div className="space-y-3">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <span className="text-xs font-bold">{t.videoStreamTitle}</span>
                      <label className="inline-flex cursor-pointer items-center gap-1.5 text-xs">
                        <input
                          type="checkbox"
                          checked={h264Only}
                          onChange={(e) => {
                            const checked = e.target.checked;
                            setH264Only(checked);
                            persistPref({ preferredH264Only: checked });
                          }}
                          className="accent-[var(--omni-primary)]"
                        />
                        <span>{t.h264OnlyLabel}</span>
                      </label>
                    </div>

                    <StreamTable
                      formats={filteredFormats}
                      selectedFormatId={selectedVideoFormatId}
                      onSelect={setSelectedVideoFormatId}
                      bestAutoLabel={t.bestAuto}
                    />

                    <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                      <div>
                        <label className="mb-1 block text-xs font-medium text-[var(--omni-text-muted)]">
                          {t.pairedAudioTitle}
                        </label>
                        <select
                          value={selectedAudioFormatId ?? ''}
                          onChange={(e) => setSelectedAudioFormatId(e.target.value || null)}
                          className="omni-control w-full border border-[var(--omni-border)] bg-[var(--omni-surface-solid)] px-2.5 py-2 text-xs"
                        >
                          <option value="">{t.bestAuto}</option>
                          {mediaInfo.audioFormats.map((a) => (
                            <option key={a.formatId} value={a.formatId}>
                              {a.resolution} · {a.ext.toUpperCase()} ({formatBytes(a.filesizeBytes)})
                            </option>
                          ))}
                        </select>
                      </div>
                      <div>
                        <label className="mb-1 block text-xs font-medium text-[var(--omni-text-muted)]">
                          {t.containerFormat}
                        </label>
                        <select
                          value={videoContainer}
                          onChange={(e) => setVideoContainer(e.target.value as VideoContainer)}
                          className="omni-control w-full border border-[var(--omni-border)] bg-[var(--omni-surface-solid)] px-2.5 py-2 text-xs"
                        >
                          <option value="mp4">MP4</option>
                          <option value="mkv">MKV</option>
                          <option value="webm">WEBM</option>
                        </select>
                      </div>
                    </div>
                  </div>
                ) : (
                  <div className="space-y-3">
                    <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                      <button
                        type="button"
                        onClick={() => {
                          setAudioStrategy('originalStream');
                          persistPref({ preferredAudioStrategy: 'originalStream' });
                        }}
                        className={`omni-control border p-2.5 text-left text-xs font-semibold ${
                          audioStrategy === 'originalStream'
                            ? 'border-[var(--omni-primary)] bg-[var(--omni-primary-container)]/50'
                            : 'border-[var(--omni-border)]'
                        }`}
                      >
                        {t.audioStrategyOriginal}
                      </button>
                      <button
                        type="button"
                        onClick={() => {
                          setAudioStrategy('transcode');
                          persistPref({ preferredAudioStrategy: 'transcode' });
                        }}
                        className={`omni-control border p-2.5 text-left text-xs font-semibold ${
                          audioStrategy === 'transcode'
                            ? 'border-[var(--omni-primary)] bg-[var(--omni-primary-container)]/50'
                            : 'border-[var(--omni-border)]'
                        }`}
                      >
                        {t.audioStrategyTranscode}
                      </button>
                    </div>

                    {audioStrategy === 'originalStream' ? (
                      <select
                        value={selectedAudioFormatId ?? ''}
                        onChange={(e) => setSelectedAudioFormatId(e.target.value || null)}
                        className="omni-control w-full border border-[var(--omni-border)] bg-[var(--omni-surface-solid)] px-3 py-2 text-xs"
                      >
                        <option value="">{t.bestAuto}</option>
                        {mediaInfo.audioFormats.map((a) => (
                          <option key={a.formatId} value={a.formatId}>
                            {a.resolution} · {a.ext.toUpperCase()} ({formatBytes(a.filesizeBytes)})
                          </option>
                        ))}
                      </select>
                    ) : (
                      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                        <div>
                          <label className="mb-1 block text-xs text-[var(--omni-text-muted)]">
                            {t.settingsDefaultAudioFormat}
                          </label>
                          <select
                            value={audioFormat}
                            onChange={(e) => setAudioFormat(e.target.value as AudioFormat)}
                            className="omni-control w-full border border-[var(--omni-border)] bg-[var(--omni-surface-solid)] px-2.5 py-2 text-xs"
                          >
                            <option value="mp3">MP3</option>
                            <option value="m4a">M4A</option>
                            <option value="flac">FLAC (無損)</option>
                            <option value="opus">OPUS</option>
                            <option value="wav">WAV</option>
                          </select>
                        </div>
                        {audioFormat !== 'flac' && audioFormat !== 'wav' ? (
                          <div>
                            <label className="mb-1 block text-xs text-[var(--omni-text-muted)]">
                              {t.audioBitrate}
                            </label>
                            <select
                              value={audioBitrateKbps}
                              onChange={(e) => {
                                const kbps = Number(e.target.value);
                                setAudioBitrateKbps(kbps);
                                persistPref({ preferredAudioBitrateKbps: kbps });
                              }}
                              className="omni-control w-full border border-[var(--omni-border)] bg-[var(--omni-surface-solid)] px-2.5 py-2 font-mono text-xs"
                            >
                              {BITRATES.map((b) => (
                                <option key={b} value={b}>
                                  {b} kbps
                                </option>
                              ))}
                            </select>
                          </div>
                        ) : null}
                      </div>
                    )}

                    <div className="flex items-center justify-between rounded-lg bg-[var(--omni-surface-muted)] px-3 py-2 text-xs">
                      <span className="text-[var(--omni-text-muted)]">{t.estimatedSize}</span>
                      <span className="font-mono font-bold">
                        {formatBytes(estimatedAudioSize)}
                      </span>
                    </div>

                    <div className="flex flex-wrap gap-4 text-xs">
                      <label className="inline-flex cursor-pointer items-center gap-1.5">
                        <input
                          type="checkbox"
                          checked={embedThumbnail}
                          onChange={(e) => setEmbedThumbnail(e.target.checked)}
                          className="accent-[var(--omni-primary)]"
                        />
                        {t.embedThumbnail}
                      </label>
                      <label className="inline-flex cursor-pointer items-center gap-1.5">
                        <input
                          type="checkbox"
                          checked={embedMetadata}
                          onChange={(e) => setEmbedMetadata(e.target.checked)}
                          className="accent-[var(--omni-primary)]"
                        />
                        {t.embedMetadata}
                      </label>
                    </div>
                  </div>
                )}

                {/* Collapsible Advanced Power Options */}
                <div className="border-t border-[var(--omni-border)] pt-2">
                  <button
                    type="button"
                    onClick={() => setShowAdvanced((v) => !v)}
                    className="flex w-full items-center justify-between py-1 text-xs font-semibold text-[var(--omni-primary)]"
                  >
                    <span className="inline-flex items-center gap-1.5">
                      <Sparkles className="h-3.5 w-3.5" />
                      {t.advancedPostProcess}
                    </span>
                    {showAdvanced ? (
                      <ChevronUp className="h-4 w-4" />
                    ) : (
                      <ChevronDown className="h-4 w-4" />
                    )}
                  </button>

                  {showAdvanced ? (
                    <div className="mt-2.5 space-y-3 rounded-lg bg-[var(--omni-surface-muted)] p-3 text-xs">
                      {/* Clip Time Trim */}
                      <div className="grid grid-cols-2 gap-2">
                        <input
                          type="text"
                          value={clipStart}
                          onChange={(e) => setClipStart(e.target.value)}
                          placeholder={t.clipStart}
                          className="omni-control border border-[var(--omni-border)] bg-[var(--omni-surface-solid)] px-2.5 py-1.5 font-mono"
                        />
                        <input
                          type="text"
                          value={clipEnd}
                          onChange={(e) => setClipEnd(e.target.value)}
                          placeholder={t.clipEnd}
                          className="omni-control border border-[var(--omni-border)] bg-[var(--omni-surface-solid)] px-2.5 py-1.5 font-mono"
                        />
                      </div>

                      {/* Subtitles */}
                      {mode === 'video' && mediaInfo.subtitles.length > 0 ? (
                        <div className="space-y-1.5">
                          <div className="font-semibold">{t.subtitlesTitle}</div>
                          <div className="flex max-h-24 flex-wrap gap-1.5 overflow-y-auto">
                            {mediaInfo.subtitles.slice(0, 20).map((sub) => {
                              const active = selectedSubLangs.includes(sub.lang);
                              return (
                                <button
                                  key={sub.lang}
                                  type="button"
                                  onClick={() =>
                                    setSelectedSubLangs((prev) =>
                                      active
                                        ? prev.filter((l) => l !== sub.lang)
                                        : [...prev, sub.lang]
                                    )
                                  }
                                  className={`rounded-full border px-2 py-0.5 font-mono text-[11px] ${
                                    active
                                      ? 'border-[var(--omni-primary)] bg-[var(--omni-primary-container)]'
                                      : 'border-[var(--omni-border)]'
                                  }`}
                                >
                                  {sub.lang}
                                </button>
                              );
                            })}
                          </div>
                          <label className="inline-flex cursor-pointer items-center gap-1.5 pt-1">
                            <input
                              type="checkbox"
                              checked={embedSubtitles}
                              onChange={(e) => setEmbedSubtitles(e.target.checked)}
                              className="accent-[var(--omni-primary)]"
                            />
                            {t.embedSubtitles}
                          </label>
                        </div>
                      ) : null}

                      {/* SponsorBlock */}
                      <div className="space-y-1.5">
                        <div className="flex items-center gap-1.5 font-semibold">
                          <ShieldAlert className="h-3.5 w-3.5 text-amber-500" />
                          {t.sponsorBlockTitle}
                        </div>
                        <div className="flex flex-wrap gap-1.5">
                          {SPONSOR_CATS.map((cat) => {
                            const active = sponsorCats.includes(cat);
                            return (
                              <button
                                key={cat}
                                type="button"
                                onClick={() => toggleSponsorCategory(cat)}
                                className={`rounded-full border px-2.5 py-0.5 text-[11px] font-medium ${
                                  active
                                    ? 'border-[var(--omni-primary)] bg-[var(--omni-primary-container)]'
                                    : 'border-[var(--omni-border)]'
                                }`}
                              >
                                {sponsorLabel(cat)}
                              </button>
                            );
                          })}
                        </div>
                      </div>

                      {/* Split Chapters */}
                      <label className="inline-flex cursor-pointer items-center gap-1.5 font-medium">
                        <input
                          type="checkbox"
                          checked={splitChapters}
                          onChange={(e) => setSplitChapters(e.target.checked)}
                          className="accent-[var(--omni-primary)]"
                        />
                        <Scissors className="h-3.5 w-3.5 text-[var(--omni-primary)]" />
                        {t.splitChapters}
                      </label>
                    </div>
                  ) : null}
                </div>

                <button
                  type="button"
                  onClick={() => void handleSubmitSingle()}
                  className="omni-primary-btn inline-flex w-full items-center justify-center gap-2 py-2.5 text-sm font-semibold hover:opacity-90"
                >
                  <Download className="h-4 w-4" />
                  {t.startDownload}
                </button>
              </OmniCard>
            )}
          </div>
        </div>
      ) : null}
    </div>
  );
}
