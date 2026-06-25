import { useCallback, useEffect, useRef, useState } from 'react';
import type { Download, DownloadFormat, DownloadQuality, Mp3Bitrate, VideoInfo } from '../types';
import {
  downloadVideo,
  downloadPlaylist,
  getAllDownloads,
  getDefaultSubtitles,
  getDefaultMp3Bitrate,
  onDownloadProgress,
  onDownloadComplete,
  onDownloadError,
  fetchVideoInfo,
  retryDownload,
  resumePendingDownloads,
  deleteDownload,
} from '../lib/tauri';
import { LiveRegion, useLiveRegion } from './accessibility/LiveRegion';

const FORMAT_OPTIONS: { value: DownloadFormat; label: string }[] = [
  { value: 'mp4', label: 'MP4' },
  { value: 'mp3', label: 'MP3' },
  { value: 'webm', label: 'WebM' },
];

const QUALITY_OPTIONS: { value: DownloadQuality; label: string }[] = [
  { value: 'best', label: 'Лучшее' },
  { value: '1080p', label: '1080p' },
  { value: '720p', label: '720p' },
  { value: '480p', label: '480p' },
];

const BITRATE_OPTIONS: { value: Mp3Bitrate; label: string }[] = [
  { value: '128', label: '128 kbps' },
  { value: '192', label: '192 kbps' },
  { value: '256', label: '256 kbps' },
  { value: '320', label: '320 kbps' },
];

export function DownloadView() {
  const [url, setUrl] = useState('');
  const [format, setFormat] = useState<DownloadFormat>('mp4');
  const [quality, setQuality] = useState<DownloadQuality>('best');
  const [downloads, setDownloads] = useState<Download[]>([]);
  const [progress, setProgress] = useState<
    Record<number, { percent: number; speed: string }>
  >({});
  const [isLoading, setIsLoading] = useState(true);
  const [isSubmitting, setIsSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [batchProgress, setBatchProgress] = useState<string | null>(null);
  const [videoInfo, setVideoInfo] = useState<VideoInfo | null>(null);
  const [isFetchingInfo, setIsFetchingInfo] = useState(false);
  const [retryingId, setRetryingId] = useState<number | null>(null);
  const [subtitles, setSubtitles] = useState(false);
  const [mp3Bitrate, setMp3Bitrate] = useState<Mp3Bitrate>('192');
  const [pendingCount, setPendingCount] = useState(0);
  const [isResuming, setIsResuming] = useState(false);
  const { announceMessage } = useLiveRegion();
  const debounceRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  // Load existing downloads
  useEffect(() => {
    let cancelled = false;

    async function loadDownloads() {
      try {
        const data = await getAllDownloads();
        if (!cancelled) {
          setDownloads(data);
          // Count pending/downloading from a previous session
          const pending = data.filter(
            (d) => d.status === 'pending' || d.status === 'downloading',
          );
          if (pending.length > 0) {
            setPendingCount(pending.length);
          }
          setIsLoading(false);
        }
      } catch {
        if (!cancelled) {
          setIsLoading(false);
        }
      }
    }

    loadDownloads();
    return () => { cancelled = true; };
  }, []);

  // Load default subtitles setting
  useEffect(() => {
    getDefaultSubtitles()
      .then((val) => setSubtitles(val))
      .catch(() => { /* keep default false */ });
  }, []);

  // Load default MP3 bitrate setting
  useEffect(() => {
    getDefaultMp3Bitrate()
      .then((val) => {
        if (BITRATE_OPTIONS.some((opt) => opt.value === val)) {
          setMp3Bitrate(val as Mp3Bitrate);
        }
      })
      .catch(() => { /* keep default 192 */ });
  }, []);

  // Listen for progress events
  useEffect(() => {
    let cancelled = false;

    const setup = async () => {
      const unlistenProgress = await onDownloadProgress((p) => {
        if (!cancelled) {
          setProgress((prev) => ({
            ...prev,
            [p.download_id]: { percent: p.percent, speed: p.speed },
          }));
        }
      });

      const unlistenComplete = await onDownloadComplete((payload) => {
        if (!cancelled) {
          setProgress((prev) => {
            const next = { ...prev };
            delete next[payload.download_id];
            return next;
          });
          // Refresh downloads list
          getAllDownloads()
            .then((data) => {
              if (!cancelled) setDownloads(data);
            })
            .catch(() => { /* ignore */ });
        }
      });

      return () => {
        unlistenProgress();
        unlistenComplete();
      };
    };

    const cleanup = setup();
    return () => {
      cancelled = true;
      cleanup.then((fn) => fn());
    };
  }, []);

  // Debounced video info fetching
  useEffect(() => {
    const trimmedUrl = url.trim();
    const isValidYouTubeUrl =
      trimmedUrl.length > 10 &&
      (trimmedUrl.includes('youtube.com') || trimmedUrl.includes('youtu.be'));

    if (!isValidYouTubeUrl) {
      setVideoInfo(null);
      return;
    }

    if (debounceRef.current) {
      clearTimeout(debounceRef.current);
    }

    debounceRef.current = setTimeout(async () => {
      setIsFetchingInfo(true);
      try {
        const info = await fetchVideoInfo(trimmedUrl);
        setVideoInfo(info);
      } catch {
        setVideoInfo(null);
      } finally {
        setIsFetchingInfo(false);
      }
    }, 800);

    return () => {
      if (debounceRef.current) {
        clearTimeout(debounceRef.current);
      }
    };
  }, [url]);

  // Listen for download errors to refresh the list
  useEffect(() => {
    let cancelled = false;

    const setup = async () => {
      const unlistenError = await onDownloadError(() => {
        if (!cancelled) {
          getAllDownloads()
            .then((data) => {
              if (!cancelled) setDownloads(data);
            })
            .catch(() => { /* ignore */ });
        }
      });

      return () => {
        unlistenError();
      };
    };

    const cleanup = setup();
    return () => {
      cancelled = true;
      cleanup.then((fn) => fn());
    };
  }, []);

  const handleSubmit = useCallback(
    async (e: React.FormEvent) => {
      e.preventDefault();

      const lines = url.split('\n').map((l) => l.trim()).filter((l) => l.length > 0);
      if (lines.length === 0) {
        setError('Введите хотя бы одну ссылку на видео');
        return;
      }

      // Deduplicate URLs
      const uniqueUrls = [...new Set(lines)];

      // Validate all URLs are YouTube
      const invalidUrls = uniqueUrls.filter(
        (u) => !u.includes('youtube.com') && !u.includes('youtu.be'),
      );
      if (invalidUrls.length > 0) {
        setError(`Некоторые ссылки не ведут на YouTube: ${invalidUrls[0]}`);
        return;
      }

      setError(null);
      setIsSubmitting(true);

      try {
        // Single URL case — check for playlist
        if (uniqueUrls.length === 1) {
          const singleUrl = uniqueUrls[0];
          const isPlaylist =
            singleUrl.includes('list=') &&
            (singleUrl.includes('/playlist') ||
              (!singleUrl.includes('watch?v=') && singleUrl.includes('list=')));

          if (isPlaylist) {
            const result = await downloadPlaylist(singleUrl, format, quality, subtitles, format === 'mp3' ? mp3Bitrate : undefined);
            const data = await getAllDownloads();
            setDownloads(data);
            announceMessage(
              `Плейлист добавлен в очередь загрузки (${result.status})`,
              'polite',
            );
            setUrl('');
            return;
          }
        }

        // Batch download — sequential, one at a time
        const total = uniqueUrls.length;
        let completed = 0;
        let failed = 0;

        for (const videoUrl of uniqueUrls) {
          setBatchProgress(`Загрузка ${completed + 1} из ${total}...`);
          announceMessage(`Загружаем ${completed + 1} из ${total}`, 'polite');

          try {
            const download = await downloadVideo(videoUrl, format, quality, subtitles, format === 'mp3' ? mp3Bitrate : undefined);
            setDownloads((prev) => [download, ...prev]);
            completed++;
          } catch (err) {
            failed++;
            const message = err instanceof Error ? err.message : 'Ошибка загрузки';
            console.error(`Failed to download ${videoUrl}:`, message);
          }
        }

        // Refresh the full list to get accurate state
        const data = await getAllDownloads();
        setDownloads(data);

        if (failed === 0) {
          announceMessage(
            `Все ${total} видео добавлены в очередь загрузки`,
            'polite',
          );
        } else {
          announceMessage(
            `Добавлено ${completed} из ${total} видео (${failed} ошибки)`,
            'polite',
          );
        }

        setUrl('');
        setVideoInfo(null);
      } catch (err) {
        const message = err instanceof Error ? err.message : 'Не удалось начать загрузку';
        setError(message);
        announceMessage(`Ошибка: ${message}`, 'assertive');
      } finally {
        setIsSubmitting(false);
        setBatchProgress(null);
      }
    },
    [url, format, quality, subtitles, mp3Bitrate, announceMessage],
  );

  const handleRetry = useCallback(
    async (downloadId: number) => {
      setRetryingId(downloadId);
      try {
        const updated = await retryDownload(downloadId);
        setDownloads((prev) =>
          prev.map((d) => (d.id === downloadId ? updated : d)),
        );
        announceMessage('Повторная загрузка запущена', 'polite');
      } catch (err) {
        const message = err instanceof Error ? err.message : 'Не удалось повторить загрузку';
        setError(message);
        announceMessage(`Ошибка: ${message}`, 'assertive');
      } finally {
        setRetryingId(null);
      }
    },
    [announceMessage],
  );

  const handleResumeAll = useCallback(async () => {
    setIsResuming(true);
    setError(null);
    try {
      const count = await resumePendingDownloads();
      if (count > 0) {
        setPendingCount(0);
        announceMessage(`Возобновлено загрузок: ${count}`, 'polite');
      } else {
        announceMessage('Нет прерванных загрузок для возобновления', 'polite');
      }
    } catch (err) {
      const message = err instanceof Error ? err.message : 'Не удалось возобновить загрузки';
      setError(message);
      announceMessage(`Ошибка: ${message}`, 'assertive');
    } finally {
      setIsResuming(false);
    }
  }, [announceMessage]);

  const handleRetryAll = useCallback(async () => {
    const failed = downloads.filter((d) => d.status === 'failed');
    if (failed.length === 0) return;
    for (const dl of failed) {
      try {
        await retryDownload(dl.id);
      } catch {
        // ignore individual failures
      }
    }
    announceMessage(`Повтор загрузки ${failed.length} файлов`, 'polite');
    // Refresh list
    const data = await getAllDownloads();
    setDownloads(data);
  }, [downloads, announceMessage]);

  const handleDeleteAllErrors = useCallback(async () => {
    const failed = downloads.filter((d) => d.status === 'failed');
    if (failed.length === 0) return;
    for (const dl of failed) {
      try {
        await deleteDownload(dl.id);
      } catch {
        // ignore individual failures
      }
    }
    setDownloads((prev) => prev.filter((d) => d.status !== 'failed'));
    announceMessage(`Удалено ${failed.length} загрузок с ошибками`, 'polite');
  }, [downloads, announceMessage]);

  const activeDownloads = downloads.filter(
    (d) => d.status === 'downloading' || d.status === 'queued',
  );
  const failedDownloads = downloads.filter((d) => d.status === 'failed');
  const completedDownloads = downloads.filter((d) => d.status === 'completed');

  return (
    <div className="lg-flex-col lg-gap-6">
      <LiveRegion message={error ?? ''} priority="assertive" />

      {/* Error Banner */}
      {error && (
        <div
          className="lg-card lg-card--compact"
          role="alert"
          style={{
            borderColor: 'rgba(239, 68, 68, 0.4)',
            background: 'rgba(239, 68, 68, 0.08)',
          }}
        >
          <div className="lg-flex lg-gap-3" style={{ alignItems: 'flex-start' }}>
            <span
              aria-hidden="true"
              style={{ fontSize: 18, lineHeight: 1, flexShrink: 0, marginTop: 2, color: 'rgba(239, 68, 68, 0.9)' }}
            >
              ⚠
            </span>
            <span className="lg-text-sm lg-font-medium" style={{ flex: 1, color: 'rgba(239, 68, 68, 0.9)' }}>
              {error}
            </span>
            <button
              type="button"
              className="lg-btn lg-btn--ghost lg-btn--sm"
              onClick={() => setError(null)}
              aria-label="Закрыть"
              style={{ flexShrink: 0, color: 'rgba(239, 68, 68, 0.7)' }}
            >
              ✕
            </button>
          </div>
        </div>
      )}

      {/* Header */}
      <div>
        <h2 className="lg-text-2xl lg-font-bold lg-text-primary">
          Загрузка видео
        </h2>
        <p
          className="lg-text-sm lg-font-normal"
          style={{ color: 'var(--lg-text-secondary)', marginTop: 'var(--lg-space-1)' }}
        >
          Вставьте одну или несколько ссылок на YouTube видео (по одной на строку)
        </p>
      </div>

      {/* Download Form */}
      <form onSubmit={handleSubmit} className="lg-card">
        <div className="lg-flex-col lg-gap-4">
          {/* URL Input */}
          <div>
            <label htmlFor="url-input" className="lg-label">
              Ссылки на видео
            </label>
            <textarea
              id="url-input"
              className={`lg-input lg-input--lg ${error ? 'lg-input--error' : ''}`}
              placeholder="https://www.youtube.com/watch?v=...&#10;https://www.youtube.com/watch?v=...&#10;https://youtu.be/..."
              value={url}
              onChange={(e) => {
                setUrl(e.target.value);
                if (error) setError(null);
              }}
              disabled={isSubmitting}
              rows={3}
              style={{ resize: 'vertical', minHeight: '80px' }}
              aria-describedby={error ? 'url-error' : undefined}
              aria-invalid={error ? 'true' : undefined}
              autoComplete="off"
              spellCheck="false"
            />
            {error && (
              <p id="url-error" className="lg-helper lg-helper--error" role="alert">
                {error}
              </p>
            )}
          </div>

          {/* Video Info Preview */}
          {(isFetchingInfo || videoInfo) && (
            <div
              className="lg-card lg-card--compact lg-card--light"
              role="status"
              aria-live="polite"
              style={{ overflow: 'hidden' }}
            >
              {isFetchingInfo ? (
                <div className="lg-flex lg-gap-2" style={{ alignItems: 'center' }}>
                  <span
                    aria-hidden="true"
                    className="lg-text-lg"
                    style={{ animation: 'lg-shimmer 1.5s ease-in-out infinite' }}
                  >
                    ⏳
                  </span>
                  <span className="lg-text-sm lg-text-muted">
                    Получаем информацию о видео...
                  </span>
                </div>
              ) : videoInfo ? (
                <div className="lg-flex lg-gap-4" style={{ alignItems: 'flex-start' }}>
                  {videoInfo.thumbnail_url && (
                    <img
                      src={videoInfo.thumbnail_url}
                      alt=""
                      style={{
                        width: 120,
                        height: 68,
                        objectFit: 'cover',
                        borderRadius: 'var(--lg-radius-sm)',
                        flexShrink: 0,
                      }}
                    />
                  )}
                  <div className="lg-flex-col lg-gap-1" style={{ minWidth: 0 }}>
                    <p className="lg-text-sm lg-font-semibold lg-text-primary" style={{
                      overflow: 'hidden',
                      textOverflow: 'ellipsis',
                      whiteSpace: 'nowrap',
                    }}>
                      {videoInfo.title}
                    </p>
                    {videoInfo.channel && (
                      <p className="lg-text-xs lg-text-secondary">
                        {videoInfo.channel}
                      </p>
                    )}
                    {videoInfo.duration_seconds != null && (
                      <p className="lg-text-xs lg-text-muted">
                        {Math.floor(videoInfo.duration_seconds / 60)}:{String(videoInfo.duration_seconds % 60).padStart(2, '0')}
                      </p>
                    )}
                  </div>
                </div>
              ) : null}
            </div>
          )}

          {/* Format & Quality Row */}
          <div className="lg-flex lg-gap-4" style={{ flexWrap: 'wrap' }}>
            <div style={{ flex: '1 1 160px' }}>
              <label htmlFor="format-select" className="lg-label">
                Формат
              </label>
              <select
                id="format-select"
                className="lg-input lg-select"
                value={format}
                onChange={(e) => setFormat(e.target.value as DownloadFormat)}
                disabled={isSubmitting}
              >
                {FORMAT_OPTIONS.map((opt) => (
                  <option key={opt.value} value={opt.value}>
                    {opt.label}
                  </option>
                ))}
              </select>
            </div>

            <div style={{ flex: '1 1 160px' }}>
              <label htmlFor="quality-select" className="lg-label">
                Качество
              </label>
              <select
                id="quality-select"
                className="lg-input lg-select"
                value={quality}
                onChange={(e) => setQuality(e.target.value as DownloadQuality)}
                disabled={isSubmitting}
              >
                {QUALITY_OPTIONS.map((opt) => (
                  <option key={opt.value} value={opt.value}>
                    {opt.label}
                  </option>
                ))}
              </select>
            </div>
          </div>

          {/* MP3 Bitrate — only shown when format is mp3 */}
          {format === 'mp3' && (
            <div style={{ flex: '1 1 160px' }}>
              <label htmlFor="bitrate-select" className="lg-label">
                Битрейт MP3
              </label>
              <select
                id="bitrate-select"
                className="lg-input lg-select"
                value={mp3Bitrate}
                onChange={(e) => setMp3Bitrate(e.target.value as Mp3Bitrate)}
                disabled={isSubmitting}
              >
                {BITRATE_OPTIONS.map((opt) => (
                  <option key={opt.value} value={opt.value}>
                    {opt.label}
                  </option>
                ))}
              </select>
            </div>
          )}

          {/* Subtitles Checkbox */}
          <div style={{ display: 'flex', alignItems: 'center', gap: 'var(--lg-space-2)' }}>
            <input
              id="subtitles-checkbox"
              type="checkbox"
              checked={subtitles}
              onChange={(e) => setSubtitles(e.target.checked)}
              disabled={isSubmitting}
              style={{ width: '18px', height: '18px', accentColor: 'var(--lg-accent)' }}
            />
            <label htmlFor="subtitles-checkbox" className="lg-text-sm lg-text-secondary" style={{ cursor: 'pointer' }}>
              Скачать субтитры (ru, en)
            </label>
          </div>

          {/* Submit Button */}
          <button
            type="submit"
            className="lg-btn lg-btn--accent lg-btn--lg"
            disabled={isSubmitting || !url.trim()}
            style={{ width: '100%' }}
          >
            {isSubmitting
              ? batchProgress ?? 'Добавление...'
              : url.split('\n').filter((l) => l.trim()).length > 1
                ? `Скачать (${url.split('\n').filter((l) => l.trim()).length})`
                : 'Скачать'}
          </button>
        </div>
      </form>

      {/* Batch Progress Indicator */}
      {batchProgress && (
        <div
          className="lg-card lg-card--compact"
          role="status"
          aria-live="polite"
        >
          <div className="lg-flex lg-gap-2" style={{ alignItems: 'center' }}>
            <span
              aria-hidden="true"
              className="lg-text-lg"
              style={{
                animation: 'lg-shimmer 1.5s ease-in-out infinite',
              }}
            >
              ⏳
            </span>
            <span className="lg-text-sm lg-font-medium lg-text-primary">
              {batchProgress}
            </span>
          </div>
        </div>
      )}

      {/* Resume Interrupted Downloads */}
      {pendingCount > 0 && (
        <div
          className="lg-card lg-card--compact"
          style={{
            borderColor: 'rgba(234, 179, 8, 0.3)',
            background: 'rgba(234, 179, 8, 0.05)',
          }}
        >
          <div className="lg-flex lg-gap-3" style={{ alignItems: 'center' }}>
            <span className="lg-badge lg-badge--warning">
              {pendingCount} прерв.
            </span>
            <span className="lg-text-sm lg-text-secondary" style={{ flex: 1 }}>
              Обнаружены незавершённые загрузки с прошлого раза
            </span>
            <button
              type="button"
              className="lg-btn lg-btn--accent lg-btn--sm"
              onClick={handleResumeAll}
              disabled={isResuming}
            >
              {isResuming ? 'Возобновление...' : 'Возобновить все прерванные'}
            </button>
          </div>
        </div>
      )}

      {/* Active Downloads */}
      {activeDownloads.length > 0 && (
        <section aria-label="Активные загрузки">
          <h3 className="lg-text-lg lg-font-semibold lg-text-secondary lg-mb-4">
            Активные загрузки ({activeDownloads.length})
          </h3>
          <div className="lg-flex-col lg-gap-3">
            {activeDownloads.map((dl) => (
              <div key={dl.id} className="lg-card lg-card--compact">
                <div className="lg-flex-col lg-gap-2">
                  <div className="lg-flex-between">
                    <span className="lg-text-sm lg-font-medium lg-text-primary">
                      Загрузка #{dl.id}
                    </span>
                    <span className="lg-text-xs lg-text-muted">
                      {dl.quality} · {dl.format.toUpperCase()}
                    </span>
                  </div>

                  {/* Progress Bar */}
                  <div className="lg-progress-track">
                    <div
                      className="lg-progress-fill"
                      style={{
                        width: `${progress[dl.id]?.percent ?? dl.progress_percent ?? 0}%`,
                      }}
                    />
                  </div>

                  <div className="lg-flex-between">
                    <span className="lg-text-xs lg-text-muted">
                      {progress[dl.id]?.percent ?? dl.progress_percent ?? 0}%
                    </span>
                    {progress[dl.id]?.speed && (
                      <span className="lg-text-xs lg-text-muted">
                        {progress[dl.id].speed}
                      </span>
                    )}
                    <span className="lg-badge lg-badge--info">
                      {dl.status === 'queued' ? 'В очереди' : 'Загружается'}
                    </span>
                  </div>
                </div>
              </div>
            ))}
          </div>
        </section>
      )}

      {/* Failed Downloads */}
      {failedDownloads.length > 0 && (
        <section aria-label="Неудачные загрузки">
          <div className="lg-flex-between" style={{ alignItems: 'center', marginBottom: 'var(--lg-space-3)' }}>
            <h3 className="lg-text-lg lg-font-semibold lg-text-secondary">
              Ошибки загрузки ({failedDownloads.length})
            </h3>
            <div className="lg-flex lg-gap-2">
              <button
                type="button"
                className="lg-btn lg-btn--sm"
                onClick={handleRetryAll}
                aria-label="Повторить все загрузки с ошибками"
              >
                Повторить все
              </button>
              <button
                type="button"
                className="lg-btn lg-btn--sm lg-btn--danger"
                onClick={handleDeleteAllErrors}
                aria-label="Удалить все загрузки с ошибками"
                style={{
                  background: 'rgba(239, 68, 68, 0.15)',
                  color: '#ef4444',
                  border: '1px solid rgba(239, 68, 68, 0.3)',
                }}
              >
                Удалить все ошибки
              </button>
            </div>
          </div>
          <div className="lg-flex-col lg-gap-2">
            {failedDownloads.map((dl) => (
              <div key={dl.id} className="lg-card lg-card--compact">
                <div className="lg-flex-between" style={{ alignItems: 'center' }}>
                  <div className="lg-flex-col lg-gap-1" style={{ minWidth: 0, flex: 1 }}>
                    <span className="lg-text-sm lg-text-primary">
                      Загрузка #{dl.id}
                    </span>
                    <span className="lg-text-xs lg-text-muted">
                      {dl.quality} · {dl.format.toUpperCase()}
                    </span>
                    {dl.error_message && (
                      <span className="lg-text-xs lg-helper--error">
                        {dl.error_message}
                      </span>
                    )}
                  </div>
                  <button
                    type="button"
                    className="lg-btn lg-btn--sm"
                    onClick={() => handleRetry(dl.id)}
                    disabled={retryingId === dl.id}
                    style={{ flexShrink: 0 }}
                  >
                    {retryingId === dl.id ? 'Повтор...' : 'Повторить'}
                  </button>
                </div>
              </div>
            ))}
          </div>
        </section>
      )}

      {/* Recent Completions */}
      {completedDownloads.length > 0 && (
        <section aria-label="Последние загрузки">
          <h3 className="lg-text-lg lg-font-semibold lg-text-secondary lg-mb-4">
            Последние загрузки
          </h3>
          <div className="lg-flex-col lg-gap-2">
            {completedDownloads.slice(0, 5).map((dl) => (
              <div key={dl.id} className="lg-card lg-card--compact">
                <div className="lg-flex-between">
                  <span className="lg-text-sm lg-text-primary">
                    Загрузка #{dl.id}
                  </span>
                  <span className="lg-badge lg-badge--success">Готово</span>
                </div>
              </div>
            ))}
          </div>
        </section>
      )}

      {/* Empty State */}
      {!isLoading && downloads.length === 0 && (
        <div
          className="lg-card"
          style={{
            textAlign: 'center',
            padding: 'var(--lg-space-12) var(--lg-space-6)',
          }}
        >
          <div style={{ fontSize: 48, marginBottom: 'var(--lg-space-4)' }} aria-hidden="true">
            ⬇
          </div>
          <p className="lg-text-lg lg-font-medium lg-text-primary">
            Нет загрузок
          </p>
          <p
            className="lg-text-sm lg-font-normal"
            style={{ color: 'var(--lg-text-muted)', marginTop: 'var(--lg-space-2)' }}
          >
            Вставьте ссылки на YouTube видео, чтобы начать
          </p>
        </div>
      )}

      {/* Loading State */}
      {isLoading && (
        <div
          style={{
            textAlign: 'center',
            padding: 'var(--lg-space-12)',
            color: 'var(--lg-text-muted)',
          }}
          role="status"
        >
          <p className="lg-text-sm">Загрузка списка...</p>
        </div>
      )}
    </div>
  );
}
