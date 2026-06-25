import { useCallback, useEffect, useState } from 'react';
import type { Playlist, SyncResult } from '../types';
import {
  getAllPlaylists,
  syncPlaylist,
  deletePlaylist,
  toggleAutoSync,
  onSyncComplete,
} from '../lib/tauri';
import { useLiveRegion } from './accessibility/LiveRegion';

export function PlaylistsView() {
  const [playlists, setPlaylists] = useState<Playlist[]>([]);
  const [isLoading, setIsLoading] = useState(true);
  const [syncingIds, setSyncingIds] = useState<Set<number>>(new Set());
  const [syncResults, setSyncResults] = useState<Map<number, SyncResult>>(new Map());
  const [autoSyncIds, setAutoSyncIds] = useState<Set<number>>(new Set());
  const [error, setError] = useState<string | null>(null);
  const { announceMessage } = useLiveRegion();

  useEffect(() => {
    let cancelled = false;

    async function load() {
      try {
        const data = await getAllPlaylists();
        if (!cancelled) {
          setPlaylists(data);
          // Load auto-sync state for each playlist
          // We'll check the DB for each playlist's auto_sync_playlist_<id> setting
          // For simplicity, we track it via the settings in the backend
          setIsLoading(false);
        }
      } catch {
        if (!cancelled) {
          setIsLoading(false);
        }
      }
    }

    load();
    return () => { cancelled = true; };
  }, []);

  // Listen for sync-complete events from background auto-sync
  useEffect(() => {
    let unlisten: (() => void) | undefined;

    onSyncComplete((payload) => {
      setSyncResults((prev) => {
        const next = new Map(prev);
        next.set(payload.playlist_id, payload.result);
        return next;
      });
      // Refresh playlist list to get updated timestamps
      getAllPlaylists().then((data) => setPlaylists(data)).catch(() => {});
      announceMessage(
        `Синхронизация завершена: ${payload.result.message}`,
        'polite',
      );
    }).then((fn) => { unlisten = fn; });

    return () => { unlisten?.(); };
  }, [announceMessage]);

  const handleSync = useCallback(
    async (id: number) => {
      setSyncingIds((prev) => new Set(prev).add(id));
      setError(null);
      try {
        const result = await syncPlaylist(id);
        setSyncResults((prev) => {
          const next = new Map(prev);
          next.set(id, result);
          return next;
        });
        announceMessage(`Синхронизация: ${result.message}`, 'polite');
        // Refresh list to get updated timestamps
        const data = await getAllPlaylists();
        setPlaylists(data);
      } catch (err) {
        const msg = err instanceof Error ? err.message : 'Ошибка синхронизации';
        setError(msg);
        announceMessage(`Ошибка: ${msg}`, 'assertive');
      } finally {
        setSyncingIds((prev) => {
          const next = new Set(prev);
          next.delete(id);
          return next;
        });
      }
    },
    [announceMessage],
  );

  const handleDelete = useCallback(
    async (id: number, title: string) => {
      const confirmed = window.confirm(`Удалить плейлист «${title}»?`);
      if (!confirmed) return;

      try {
        await deletePlaylist(id);
        setPlaylists((prev) => prev.filter((p) => p.id !== id));
        setSyncResults((prev) => {
          const next = new Map(prev);
          next.delete(id);
          return next;
        });
        announceMessage(`Плейлист «${title}» удалён`, 'polite');
      } catch (err) {
        const msg = err instanceof Error ? err.message : 'Ошибка удаления';
        setError(msg);
        announceMessage(`Ошибка: ${msg}`, 'assertive');
      }
    },
    [announceMessage],
  );

  const handleToggleAutoSync = useCallback(
    async (id: number, enabled: boolean) => {
      try {
        await toggleAutoSync(id, enabled);
        setAutoSyncIds((prev) => {
          const next = new Set(prev);
          if (enabled) {
            next.add(id);
          } else {
            next.delete(id);
          }
          return next;
        });
        announceMessage(
          enabled ? 'Авто-синхронизация включена' : 'Авто-синхронизация выключена',
          'polite',
        );
      } catch (err) {
        const msg = err instanceof Error ? err.message : 'Ошибка настройки';
        setError(msg);
        announceMessage(`Ошибка: ${msg}`, 'assertive');
      }
    },
    [announceMessage],
  );

  return (
    <div className="lg-flex-col lg-gap-6">
      {/* Header */}
      <div className="lg-flex-between">
        <div>
          <h2 className="lg-text-2xl lg-font-bold lg-text-primary">Плейлисты</h2>
          <p
            className="lg-text-sm lg-font-normal"
            style={{ color: 'var(--lg-text-secondary)', marginTop: 'var(--lg-space-1)' }}
          >
            Управление сохранёнными плейлистами
          </p>
        </div>
        <span className="lg-badge lg-badge--neutral">
          {playlists.length} {playlists.length === 1 ? 'плейлист' : 'плейлистов'}
        </span>
      </div>

      {/* Error */}
      {error && (
        <div
          className="lg-card lg-card--compact"
          style={{ borderColor: 'rgba(239, 68, 68, 0.4)' }}
          role="alert"
        >
          <div className="lg-flex-between">
            <span className="lg-text-sm" style={{ color: 'rgba(239, 68, 68, 0.9)' }}>
              {error}
            </span>
            <button
              className="lg-btn lg-btn--ghost lg-btn--sm"
              onClick={() => setError(null)}
              aria-label="Закрыть ошибку"
            >
              ✕
            </button>
          </div>
        </div>
      )}

      {/* Loading */}
      {isLoading && (
        <div
          style={{
            textAlign: 'center',
            padding: 'var(--lg-space-12)',
            color: 'var(--lg-text-muted)',
          }}
          role="status"
        >
          <p className="lg-text-sm">Загрузка плейлистов...</p>
        </div>
      )}

      {/* Playlists List */}
      {!isLoading && playlists.length > 0 && (
        <div className="lg-flex-col lg-gap-3">
          {playlists.map((pl) => {
            const isSyncing = syncingIds.has(pl.id);
            const syncResult = syncResults.get(pl.id);

            return (
              <div key={pl.id} className="lg-card">
                <div className="lg-flex lg-gap-4" style={{ alignItems: 'flex-start' }}>
                  {/* Thumbnail placeholder */}
                  <div
                    className="lg-radius-md"
                    style={{
                      width: 80,
                      height: 56,
                      background: 'rgba(255,255,255,0.06)',
                      display: 'flex',
                      alignItems: 'center',
                      justifyContent: 'center',
                      flexShrink: 0,
                      fontSize: 'var(--lg-text-xl)',
                      color: 'var(--lg-text-muted)',
                    }}
                    aria-hidden="true"
                  >
                    ☰
                  </div>

                  {/* Info */}
                  <div className="lg-flex-col lg-gap-1" style={{ flex: 1, minWidth: 0 }}>
                    <h3 className="lg-text-base lg-font-semibold lg-text-primary" style={{
                      overflow: 'hidden',
                      textOverflow: 'ellipsis',
                      whiteSpace: 'nowrap',
                    }}>
                      {pl.title}
                    </h3>
                    {pl.channel_name && (
                      <p className="lg-text-xs lg-text-secondary">
                        {pl.channel_name}
                      </p>
                    )}
                    <div className="lg-flex lg-gap-3" style={{ alignItems: 'center' }}>
                      <span className="lg-text-xs lg-text-muted">
                        {pl.video_count} видео
                      </span>
                      <span className="lg-text-xs lg-text-muted">
                        Обновлён: {new Date(pl.updated_at).toLocaleString('ru-RU')}
                      </span>
                    </div>

                    {/* Sync result */}
                    {syncResult && (
                      <div
                        className="lg-text-xs"
                        style={{
                          color: syncResult.new_videos_found > 0
                            ? 'rgba(34, 197, 94, 0.9)'
                            : 'var(--lg-text-muted)',
                          marginTop: 'var(--lg-space-1)',
                        }}
                      >
                        {syncResult.new_videos_found > 0
                          ? `Найдено новых: ${syncResult.new_videos_found}, загружено: ${syncResult.downloads_started}`
                          : syncResult.message}
                      </div>
                    )}
                  </div>

                  {/* Actions */}
                  <div className="lg-flex lg-gap-2" style={{ flexShrink: 0, flexDirection: 'column', alignItems: 'flex-end' }}>
                    <div className="lg-flex lg-gap-2">
                      <button
                        className="lg-btn lg-btn--sm"
                        onClick={() => handleSync(pl.id)}
                        disabled={isSyncing}
                        aria-label={`Синхронизировать плейлист «${pl.title}»`}
                      >
                        {isSyncing ? '⟳' : '↻'} {isSyncing ? 'Синхронизация...' : 'Синхронизировать'}
                      </button>
                      <button
                        className="lg-btn lg-btn--sm lg-btn--dark"
                        onClick={() => handleDelete(pl.id, pl.title)}
                        aria-label={`Удалить плейлист «${pl.title}»`}
                      >
                        Удалить
                      </button>
                    </div>

                    {/* Auto-sync toggle */}
                    <label
                      className="lg-flex lg-gap-2"
                      style={{
                        alignItems: 'center',
                        cursor: 'pointer',
                        marginTop: 'var(--lg-space-1)',
                      }}
                    >
                      <input
                        type="checkbox"
                        checked={autoSyncIds.has(pl.id)}
                        onChange={(e) => handleToggleAutoSync(pl.id, e.target.checked)}
                        style={{ cursor: 'pointer' }}
                        aria-label={`Авто-синхронизация для «${pl.title}»`}
                      />
                      <span className="lg-text-xs lg-text-muted">
                        Авто-синхронизация
                      </span>
                    </label>
                  </div>
                </div>
              </div>
            );
          })}
        </div>
      )}

      {/* Empty State */}
      {!isLoading && playlists.length === 0 && (
        <div
          className="lg-card"
          style={{
            textAlign: 'center',
            padding: 'var(--lg-space-12) var(--lg-space-6)',
          }}
        >
          <div style={{ fontSize: 48, marginBottom: 'var(--lg-space-4)' }} aria-hidden="true">
            ☰
          </div>
          <p className="lg-text-lg lg-font-medium lg-text-primary">
            Нет сохранённых плейлистов
          </p>
          <p
            className="lg-text-sm lg-font-normal"
            style={{ color: 'var(--lg-text-muted)', marginTop: 'var(--lg-space-2)' }}
          >
            Скопируйте ссылку на плейлист YouTube и скачайте его
          </p>
        </div>
      )}
    </div>
  );
}
