import { useCallback, useEffect, useMemo, useState } from 'react';
import type { Download } from '../types';
import { getAllDownloads } from '../lib/tauri';
import { formatBytes } from '../utils/format';

type FilterType = 'all' | 'videos' | 'audio';

export function LibraryView() {
  const [downloads, setDownloads] = useState<Download[]>([]);
  const [isLoading, setIsLoading] = useState(true);
  const [filter, setFilter] = useState<FilterType>('all');

  useEffect(() => {
    let cancelled = false;

    async function load() {
      try {
        const data = await getAllDownloads();
        if (!cancelled) {
          setDownloads(data.filter((d) => d.status === 'completed'));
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

  const filteredDownloads = useMemo(() => {
    switch (filter) {
      case 'videos':
        return downloads.filter((d) => d.format === 'mp4' || d.format === 'webm');
      case 'audio':
        return downloads.filter((d) => d.format === 'mp3');
      default:
        return downloads;
    }
  }, [downloads, filter]);

  const handleOpenLocation = useCallback(async (filePath: string | null) => {
    if (!filePath) return;
    // In Tauri, we'd use shell.open or similar. For now, just show the path.
    window.alert(`Файл: ${filePath}`);
  }, []);

  const filters: { id: FilterType; label: string; count: number }[] = [
    { id: 'all', label: 'Все', count: downloads.length },
    {
      id: 'videos',
      label: 'Видео',
      count: downloads.filter(
        (d) => d.format === 'mp4' || d.format === 'webm',
      ).length,
    },
    {
      id: 'audio',
      label: 'Аудио',
      count: downloads.filter((d) => d.format === 'mp3').length,
    },
  ];

  return (
    <div className="lg-flex-col lg-gap-6">
      {/* Header */}
      <div>
        <h2 className="lg-text-2xl lg-font-bold lg-text-primary">Библиотека</h2>
        <p
          className="lg-text-sm lg-font-normal"
          style={{ color: 'var(--lg-text-secondary)', marginTop: 'var(--lg-space-1)' }}
        >
          Все скачанные файлы
        </p>
      </div>

      {/* Filters */}
      <div className="lg-flex lg-gap-2" role="tablist" aria-label="Фильтр по типу">
        {filters.map((f) => {
          const isActive = f.id === filter;
          return (
            <button
              key={f.id}
              role="tab"
              aria-selected={isActive}
              className="lg-btn lg-btn--sm"
              onClick={() => setFilter(f.id)}
              style={{
                background: isActive ? 'rgba(100, 180, 255, 0.15)' : undefined,
                color: isActive ? 'var(--lg-accent)' : undefined,
                border: isActive
                  ? '1px solid rgba(100, 180, 255, 0.25)'
                  : undefined,
              }}
            >
              {f.label} ({f.count})
            </button>
          );
        })}
      </div>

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
          <p className="lg-text-sm">Загрузка библиотеки...</p>
        </div>
      )}

      {/* Files Grid */}
      {!isLoading && filteredDownloads.length > 0 && (
        <div
          className="lg-grid lg-gap-3"
          style={{
            gridTemplateColumns: 'repeat(auto-fill, minmax(280px, 1fr))',
          }}
        >
          {filteredDownloads.map((dl) => (
            <button
              key={dl.id}
              className="lg-card"
              onClick={() => handleOpenLocation(dl.file_path)}
              style={{
                textAlign: 'left',
                cursor: 'pointer',
                width: '100%',
              }}
              aria-label={`Открыть файл: Загрузка ${dl.id}, ${dl.format.toUpperCase()}, ${dl.file_size_bytes ? formatBytes(dl.file_size_bytes) : 'неизвестный размер'}`}
            >
              {/* Format Badge */}
              <div className="lg-flex-between lg-mb-3">
                <span
                  className="lg-badge lg-badge--info"
                  style={{ textTransform: 'uppercase' }}
                >
                  {dl.format}
                </span>
                <span className="lg-text-xs lg-text-muted">
                  {dl.quality}
                </span>
              </div>

              {/* File Info */}
              <h3 className="lg-text-sm lg-font-medium lg-text-primary lg-mb-2">
                Загрузка #{dl.id}
              </h3>

              <div className="lg-flex-col lg-gap-1">
                {dl.file_size_bytes != null && (
                  <p className="lg-text-xs lg-text-secondary">
                    {formatBytes(dl.file_size_bytes)}
                  </p>
                )}
                <p className="lg-text-xs lg-text-muted">
                  {new Date(dl.created_at).toLocaleDateString('ru-RU', {
                    day: 'numeric',
                    month: 'short',
                    year: 'numeric',
                  })}
                </p>
              </div>

              {/* Path preview */}
              {dl.file_path && (
                <p
                  className="lg-text-xs lg-font-normal lg-mt-2"
                  style={{
                    color: 'var(--lg-text-muted)',
                    overflow: 'hidden',
                    textOverflow: 'ellipsis',
                    whiteSpace: 'nowrap',
                  }}
                >
                  {dl.file_path.split('/').pop()}
                </p>
              )}
            </button>
          ))}
        </div>
      )}

      {/* Empty State */}
      {!isLoading && filteredDownloads.length === 0 && (
        <div
          className="lg-card"
          style={{
            textAlign: 'center',
            padding: 'var(--lg-space-12) var(--lg-space-6)',
          }}
        >
          <div style={{ fontSize: 48, marginBottom: 'var(--lg-space-4)' }} aria-hidden="true">
            ◈
          </div>
          <p className="lg-text-lg lg-font-medium lg-text-primary">
            Библиотека пуста
          </p>
          <p
            className="lg-text-sm lg-font-normal"
            style={{ color: 'var(--lg-text-muted)', marginTop: 'var(--lg-space-2)' }}
          >
            Скачанные файлы появятся здесь
          </p>
        </div>
      )}
    </div>
  );
}
