import { useCallback, useEffect, useState } from 'react';
import type { Mp3Bitrate, YtDlpUpdateCheck } from '../types';
import {
  getDownloadFolder,
  openDownloadFolder,
  getDefaultFormat,
  setDefaultFormat,
  getAutoSync,
  setAutoSync,
  getMcpServerStatus,
  getDefaultSubtitles,
  setDefaultSubtitles,
  getCookiesEnabled,
  setCookiesEnabled,
  getCookieBrowser,
  setCookieBrowser,
  getCookiesFilePath,
  setCookiesFilePath,
  getDefaultMp3Bitrate,
  setDefaultMp3Bitrate,
  checkYtDlpVersion,
  checkYtDlpUpdateAvailable,
  updateYtDlp,
  onYtDlpUpdateProgress,
} from '../lib/tauri';
import type { YtDlpUpdateProgress } from '../types';
import { useLiveRegion } from './accessibility/LiveRegion';

export function SettingsView() {
  const [downloadFolder, setDownloadFolder] = useState<string>('');
  const [defaultFormat, setDefaultFormatState] = useState('mp4');
  const [autoSync, setAutoSyncState] = useState(false);
  const [mcpConnected, setMcpConnected] = useState(false);
  const [cookiesEnabled, setCookiesEnabledState] = useState(false);
  const [cookieBrowser, setCookieBrowserState] = useState('chrome');
  const [cookiesFilePath, setCookiesFilePathState] = useState('');
  const [defaultSubtitles, setDefaultSubtitlesState] = useState(false);
  const [defaultMp3Bitrate, setDefaultMp3BitrateState] = useState<Mp3Bitrate>('192');
  const [isLoading, setIsLoading] = useState(true);
  const { announceMessage } = useLiveRegion();

  // yt-dlp update state
  const [ytDlpVersion, setYtDlpVersion] = useState<string>('');
  const [updateCheck, setUpdateCheck] = useState<YtDlpUpdateCheck | null>(null);
  const [isUpdating, setIsUpdating] = useState(false);
  const [updateProgress, setUpdateProgress] = useState<YtDlpUpdateProgress | null>(null);
  const [updateError, setUpdateError] = useState<string | null>(null);
  const [updateSuccess, setUpdateSuccess] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;

    async function load() {
      try {
        const [folder, format, sync, mcp, subs, cookies, browser, mp3Bitrate, cookiesPath, ytDlpVer, updateCheckResult] = await Promise.allSettled([
          getDownloadFolder(),
          getDefaultFormat(),
          getAutoSync(),
          getMcpServerStatus(),
          getDefaultSubtitles(),
          getCookiesEnabled(),
          getCookieBrowser(),
          getDefaultMp3Bitrate(),
          getCookiesFilePath(),
          checkYtDlpVersion(),
          checkYtDlpUpdateAvailable(),
        ]);

        if (!cancelled) {
          if (folder.status === 'fulfilled') setDownloadFolder(folder.value);
          if (format.status === 'fulfilled') setDefaultFormatState(format.value);
          if (sync.status === 'fulfilled') setAutoSyncState(sync.value);
          if (mcp.status === 'fulfilled') setMcpConnected(mcp.value);
          if (subs.status === 'fulfilled') setDefaultSubtitlesState(subs.value);
          if (cookies.status === 'fulfilled') setCookiesEnabledState(cookies.value);
          if (browser.status === 'fulfilled') setCookieBrowserState(browser.value);
          if (cookiesPath.status === 'fulfilled' && cookiesPath.value) setCookiesFilePathState(cookiesPath.value);
          if (mp3Bitrate.status === 'fulfilled') {
            const valid = ['128', '192', '256', '320'];
            if (valid.includes(mp3Bitrate.value)) {
              setDefaultMp3BitrateState(mp3Bitrate.value as Mp3Bitrate);
            }
          }
          if (ytDlpVer.status === 'fulfilled') {
            setYtDlpVersion(ytDlpVer.value);
          }
          if (updateCheckResult.status === 'fulfilled') {
            setUpdateCheck(updateCheckResult.value);
          }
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

  const handleFormatChange = useCallback(
    async (format: string) => {
      try {
        await setDefaultFormat(format);
        setDefaultFormatState(format);
        announceMessage('Формат по умолчанию обновлён', 'polite');
      } catch {
        announceMessage('Не удалось изменить формат', 'assertive');
      }
    },
    [announceMessage],
  );

  const handleAutoSyncToggle = useCallback(async () => {
    const newValue = !autoSync;
    try {
      await setAutoSync(newValue);
      setAutoSyncState(newValue);
      announceMessage(
        newValue ? 'Автосинхронизация включена' : 'Автосинхронизация выключена',
        'polite',
      );
    } catch {
      announceMessage('Не удалось изменить настройку', 'assertive');
    }
  }, [autoSync, announceMessage]);

  const handleOpenFolder = useCallback(async () => {
    try {
      await openDownloadFolder();
    } catch {
      announceMessage('Не удалось открыть папку', 'assertive');
    }
  }, [announceMessage]);

  const handleCookiesToggle = useCallback(async () => {
    const newValue = !cookiesEnabled;
    try {
      await setCookiesEnabled(newValue);
      setCookiesEnabledState(newValue);
      announceMessage(
        newValue ? 'Cookies включены' : 'Cookies выключены',
        'polite',
      );
    } catch {
      announceMessage('Не удалось изменить настройку cookies', 'assertive');
    }
  }, [cookiesEnabled, announceMessage]);

  const handleCookiesFilePathChange = useCallback(async (value: string) => {
    try {
      await setCookiesFilePath(value);
      setCookiesFilePathState(value);
      announceMessage('Путь к cookies.txt обновлён', 'polite');
    } catch {
      announceMessage('Не удалось сохранить путь к cookies.txt', 'assertive');
    }
  }, [announceMessage]);

  const handleCookieBrowserChange = useCallback(
    async (browser: string) => {
      try {
        await setCookieBrowser(browser);
        setCookieBrowserState(browser);
        announceMessage('Браузер для cookies обновлён', 'polite');
      } catch {
        announceMessage('Не удалось изменить браузер', 'assertive');
      }
    },
    [announceMessage],
  );

  const handleSubtitlesToggle = useCallback(async () => {
    const newValue = !defaultSubtitles;
    try {
      await setDefaultSubtitles(newValue);
      setDefaultSubtitlesState(newValue);
      announceMessage(
        newValue ? 'Субтитры по умолчанию включены' : 'Субтитры по умолчанию выключены',
        'polite',
      );
    } catch {
      announceMessage('Не удалось изменить настройку субтитров', 'assertive');
    }
  }, [defaultSubtitles, announceMessage]);

  const handleMp3BitrateChange = useCallback(
    async (value: string) => {
      const bitrate = value as Mp3Bitrate;
      try {
        await setDefaultMp3Bitrate(bitrate);
        setDefaultMp3BitrateState(bitrate);
        announceMessage('Битрейт MP3 по умолчанию обновлён', 'polite');
      } catch {
        announceMessage('Не удалось изменить битрейт MP3', 'assertive');
      }
    },
    [announceMessage],
  );

  const handleUpdateYtDlp = useCallback(async () => {
    setIsUpdating(true);
    setUpdateProgress(null);
    setUpdateError(null);
    setUpdateSuccess(null);
    announceMessage('Обновление yt-dlp начато', 'polite');

    // Listen for progress events
    const unlisten = await onYtDlpUpdateProgress((progress) => {
      setUpdateProgress(progress);
    });

    try {
      const newVersion = await updateYtDlp();
      setYtDlpVersion(newVersion);
      setUpdateSuccess(`yt-dlp обновлён до версии ${newVersion}`);
      announceMessage(`yt-dlp успешно обновлён до версии ${newVersion}`, 'polite');
    } catch (err) {
      const msg = typeof err === 'string' ? err : 'Не удалось обновить yt-dlp';
      setUpdateError(msg);
      announceMessage(`Ошибка обновления: ${msg}`, 'assertive');
    } finally {
      unlisten();
      setIsUpdating(false);
    }
  }, [announceMessage]);

  const handleCloseUpdateDialog = useCallback(() => {
    setUpdateProgress(null);
    setUpdateError(null);
    setUpdateSuccess(null);
  }, []);

  if (isLoading) {
    return (
      <div
        style={{
          textAlign: 'center',
          padding: 'var(--lg-space-12)',
          color: 'var(--lg-text-muted)',
        }}
        role="status"
      >
        <p className="lg-text-sm">Загрузка настроек...</p>
      </div>
    );
  }

  return (
    <div className="lg-flex-col lg-gap-6">
      {/* Header */}
      <div>
        <h2 className="lg-text-2xl lg-font-bold lg-text-primary">Настройки</h2>
        <p
          className="lg-text-sm lg-font-normal"
          style={{ color: 'var(--lg-text-secondary)', marginTop: 'var(--lg-space-1)' }}
        >
          Настройки приложения
        </p>
      </div>

      {/* Download Folder */}
      <section className="lg-card" aria-labelledby="folder-heading">
        <h3 id="folder-heading" className="lg-text-base lg-font-semibold lg-text-primary lg-mb-4">
          Папка загрузок
        </h3>
        <div className="lg-flex-col lg-gap-3">
          <div
            className="lg-input"
            style={{
              display: 'flex',
              alignItems: 'center',
              overflow: 'hidden',
              textOverflow: 'ellipsis',
              whiteSpace: 'nowrap',
            }}
          >
            <span className="lg-text-sm lg-text-secondary">
              {downloadFolder || 'Не указана'}
            </span>
          </div>
          <button
            className="lg-btn lg-btn--sm"
            onClick={handleOpenFolder}
            disabled={!downloadFolder}
            aria-label="Открыть папку загрузок в файловом менеджере"
          >
            Открыть папку загрузок
          </button>
        </div>
      </section>

      {/* Default Format */}
      <section className="lg-card" aria-labelledby="format-heading">
        <h3 id="format-heading" className="lg-text-base lg-font-semibold lg-text-primary lg-mb-4">
          Формат по умолчанию
        </h3>
        <div className="lg-flex lg-gap-2">
          {['mp4', 'mp3', 'webm'].map((fmt) => {
            const isActive = defaultFormat === fmt;
            return (
              <button
                key={fmt}
                className="lg-btn lg-btn--sm"
                onClick={() => handleFormatChange(fmt)}
                aria-pressed={isActive}
                style={{
                  textTransform: 'uppercase',
                  background: isActive ? 'rgba(100, 180, 255, 0.15)' : undefined,
                  color: isActive ? 'var(--lg-accent)' : undefined,
                  border: isActive
                    ? '1px solid rgba(100, 180, 255, 0.25)'
                    : undefined,
                }}
              >
                {fmt}
              </button>
            );
          })}
        </div>
      </section>

      {/* Default MP3 Bitrate */}
      <section className="lg-card" aria-labelledby="bitrate-heading">
        <h3 id="bitrate-heading" className="lg-text-base lg-font-semibold lg-text-primary lg-mb-4">
          Битрейт MP3 по умолчанию
        </h3>
        <p className="lg-text-sm lg-text-secondary" style={{ marginBottom: 'var(--lg-space-3)' }}>
          Используется при скачивании в формате MP3
        </p>
        <div className="lg-flex lg-gap-2">
          {(['128', '192', '256', '320'] as Mp3Bitrate[]).map((br) => {
            const isActive = defaultMp3Bitrate === br;
            return (
              <button
                key={br}
                className="lg-btn lg-btn--sm"
                onClick={() => handleMp3BitrateChange(br)}
                aria-pressed={isActive}
                style={{
                  background: isActive ? 'rgba(100, 180, 255, 0.15)' : undefined,
                  color: isActive ? 'var(--lg-accent)' : undefined,
                  border: isActive
                    ? '1px solid rgba(100, 180, 255, 0.25)'
                    : undefined,
                }}
              >
                {br} kbps
              </button>
            );
          })}
        </div>
      </section>

      {/* Auto Sync */}
      <section className="lg-card" aria-labelledby="sync-heading">
        <h3 id="sync-heading" className="lg-text-base lg-font-semibold lg-text-primary lg-mb-4">
          Автосинхронизация
        </h3>
        <div className="lg-flex-between">
          <div>
            <p className="lg-text-sm lg-text-secondary">
              Автоматически обновлять плейлисты
            </p>
            <p className="lg-text-xs lg-text-muted" style={{ marginTop: 'var(--lg-space-1)' }}>
              Проверять обновления плейлистов при запуске
            </p>
          </div>
          <button
            className={`lg-toggle ${autoSync ? 'lg-toggle--active' : ''}`}
            onClick={handleAutoSyncToggle}
            role="switch"
            aria-checked={autoSync}
            aria-label="Автосинхронизация плейлистов"
          />
        </div>
      </section>

      {/* Default Subtitles */}
      <section className="lg-card" aria-labelledby="subtitles-heading">
        <h3 id="subtitles-heading" className="lg-text-base lg-font-semibold lg-text-primary lg-mb-4">
          Субтитры
        </h3>
        <div className="lg-flex-between">
          <div>
            <p className="lg-text-sm lg-text-secondary">
              Скачивать субтитры по умолчанию
            </p>
            <p className="lg-text-xs lg-text-muted" style={{ marginTop: 'var(--lg-space-1)' }}>
              Субтитры на русском и английском языках (ru, en, auto)
            </p>
          </div>
          <button
            className={`lg-toggle ${defaultSubtitles ? 'lg-toggle--active' : ''}`}
            onClick={handleSubtitlesToggle}
            role="switch"
            aria-checked={defaultSubtitles}
            aria-label="Скачивать субтитры по умолчанию"
          />
        </div>
      </section>

      {/* Cookies */}
      <section className="lg-card" aria-labelledby="cookies-heading">
        <h3 id="cookies-heading" className="lg-text-base lg-font-semibold lg-text-primary lg-mb-4">
          Cookies
        </h3>
        <div className="lg-flex-col lg-gap-4">
          <div className="lg-flex-between">
            <div>
              <p className="lg-text-sm lg-text-secondary">
                Использовать cookies браузера
              </p>
              <p className="lg-text-xs lg-text-muted" style={{ marginTop: 'var(--lg-space-1)' }}>
                Позволяет скачивать приватные и возрастные видео
              </p>
            </div>
            <button
              className={`lg-toggle ${cookiesEnabled ? 'lg-toggle--active' : ''}`}
              onClick={handleCookiesToggle}
              role="switch"
              aria-checked={cookiesEnabled}
              aria-label="Использовать cookies браузера для скачивания"
            />
          </div>
          {cookiesEnabled && (
            <div>
              <label
                htmlFor="cookie-browser-select"
                className="lg-text-sm lg-text-secondary"
                style={{ display: 'block', marginBottom: 'var(--lg-space-1)' }}
              >
                Браузер
              </label>
              <select
                id="cookie-browser-select"
                className="lg-input"
                value={cookieBrowser}
                onChange={(e) => handleCookieBrowserChange(e.target.value)}
                style={{ width: '100%' }}
                aria-label="Выбрать браузер для извлечения cookies"
              >
                <option value="chrome">Google Chrome</option>
                <option value="firefox">Mozilla Firefox</option>
                <option value="safari">Safari</option>
                <option value="brave">Brave</option>
                <option value="edge">Microsoft Edge</option>
                <option value="opera">Opera</option>
              </select>
            </div>
          )}
          {cookiesEnabled && (
            <div>
              <label
                htmlFor="cookies-file-path"
                className="lg-text-sm lg-text-secondary"
                style={{ display: 'block', marginBottom: 'var(--lg-space-1)' }}
              >
                Cookies.txt (опционально)
              </label>
              <p className="lg-text-xs lg-text-muted" style={{ marginBottom: 'var(--lg-space-1)' }}>
                Путь к файлу cookies.txt для ручного импорта
              </p>
              <input
                id="cookies-file-path"
                type="text"
                className="lg-input"
                value={cookiesFilePath}
                onChange={(e) => handleCookiesFilePathChange(e.target.value)}
                placeholder="~/Downloads/autozakachka/cookies.txt"
                style={{ width: '100%' }}
                aria-label="Путь к файлу cookies.txt"
              />
            </div>
          )}
        </div>
      </section>

      {/* MCP Server Status */}
      <section className="lg-card" aria-labelledby="mcp-heading">
        <h3 id="mcp-heading" className="lg-text-base lg-font-semibold lg-text-primary lg-mb-4">
          MCP Сервер
        </h3>
        <div className="lg-flex-between">
          <p className="lg-text-sm lg-text-secondary">
            Статус подключения
          </p>
          <span
            className={`lg-badge ${mcpConnected ? 'lg-badge--success' : 'lg-badge--error'}`}
          >
            {mcpConnected ? '● Подключён' : '● Отключён'}
          </span>
        </div>
      </section>

      {/* yt-dlp Update */}
      <section className="lg-card" aria-labelledby="ytdlp-heading">
        <h3 id="ytdlp-heading" className="lg-text-base lg-font-semibold lg-text-primary lg-mb-4">
          Обновление yt-dlp
        </h3>
        <div className="lg-flex-between">
          <div>
            <p className="lg-text-sm lg-text-secondary">
              Текущая версия
            </p>
            <p
              className="lg-text-xs lg-text-muted"
              style={{ marginTop: 'var(--lg-space-1)' }}
            >
              {ytDlpVersion || 'Загрузка...'}
            </p>
            {updateCheck && !updateCheck.update_available && (
              <p
                className="lg-text-xs"
                style={{ marginTop: 'var(--lg-space-2)', color: 'var(--lg-accent)' }}
                role="status"
              >
                Обновлять не надо, обновлений нет
              </p>
            )}
            {updateCheck && updateCheck.update_available && (
              <p
                className="lg-text-xs"
                style={{ marginTop: 'var(--lg-space-2)', color: 'var(--lg-accent)' }}
                role="status"
              >
                Доступна версия {updateCheck.latest_version}
              </p>
            )}
          </div>
          <button
            className="lg-btn lg-btn--accent lg-btn--sm"
            onClick={handleUpdateYtDlp}
            disabled={isUpdating || (updateCheck !== null && !updateCheck.update_available)}
            aria-label={`Обновить yt-dlp. Текущая версия: ${ytDlpVersion || 'неизвестна'}. ${updateCheck && !updateCheck.update_available ? 'Обновлений нет.' : ''}`}
          >
            {isUpdating ? 'Обновление...' : 'Обновить yt-dlp'}
          </button>
        </div>
      </section>

      {/* Update Progress Modal Overlay */}
      {(isUpdating || updateProgress || updateError || updateSuccess) && (
        <div
          role="dialog"
          aria-modal="true"
          aria-labelledby="update-dialog-title"
          aria-live="assertive"
          style={{
            position: 'fixed',
            inset: 0,
            zIndex: 'var(--lg-z-modal)',
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'center',
            padding: 'var(--lg-space-6)',
            background: 'rgba(0, 0, 0, 0.5)',
            backdropFilter: 'blur(8px)',
            WebkitBackdropFilter: 'blur(8px)',
          }}
          onClick={(e) => {
            if (e.target === e.currentTarget && !isUpdating) {
              handleCloseUpdateDialog();
            }
          }}
        >
          <div
            className="lg-card lg-card--heavy"
            style={{
              width: '100%',
              maxWidth: 420,
              padding: 'var(--lg-space-8)',
            }}
            onClick={(e) => e.stopPropagation()}
          >
            <h4
              id="update-dialog-title"
              className="lg-text-lg lg-font-bold lg-text-primary lg-mb-4"
            >
              Обновление yt-dlp
            </h4>

            {/* Version info */}
            <div className="lg-flex-col lg-gap-2" style={{ marginBottom: 'var(--lg-space-6)' }}>
              <p className="lg-text-sm lg-text-secondary">
                Текущая версия: <span className="lg-text-primary">{ytDlpVersion || '—'}</span>
              </p>
            </div>

            {/* Progress bar */}
            {updateProgress && (
              <div
                style={{ marginBottom: 'var(--lg-space-6)' }}
                role="progressbar"
                aria-valuenow={Math.round(updateProgress.percent)}
                aria-valuemin={0}
                aria-valuemax={100}
                aria-label={`Прогресс обновления: ${Math.round(updateProgress.percent)}%`}
              >
                {/* Track */}
                <div
                  style={{
                    width: '100%',
                    height: 8,
                    borderRadius: 'var(--lg-radius-full)',
                    background: 'rgba(255, 255, 255, 0.10)',
                    overflow: 'hidden',
                    marginBottom: 'var(--lg-space-2)',
                  }}
                >
                  {/* Fill */}
                  <div
                    style={{
                      width: `${Math.min(updateProgress.percent, 100)}%`,
                      height: '100%',
                      borderRadius: 'var(--lg-radius-full)',
                      background: 'var(--lg-accent)',
                      transition: 'width 0.3s ease',
                    }}
                  />
                </div>

                {/* Stats */}
                <div className="lg-flex-col lg-gap-1">
                  <p className="lg-text-xs lg-text-secondary">
                    {Math.round(updateProgress.percent)}%
                    {updateProgress.downloaded_mb > 0 && (
                      <> — {updateProgress.downloaded_mb.toFixed(1)} МБ</>
                    )}
                  </p>
                  {updateProgress.speed_mb_s > 0 && (
                    <p className="lg-text-xs lg-text-muted">
                      {updateProgress.speed_mb_s.toFixed(1)} МБ/с
                      {updateProgress.eta_seconds > 0 && (
                        <> — Осталось {updateProgress.eta_seconds} сек</>
                      )}
                    </p>
                  )}
                  <p className="lg-text-xs lg-text-secondary" style={{ marginTop: 'var(--lg-space-1)' }}>
                    {updateProgress.status}
                  </p>
                </div>
              </div>
            )}

            {/* Success message */}
            {updateSuccess && !isUpdating && (
              <div
                style={{
                  padding: 'var(--lg-space-3)',
                  borderRadius: 'var(--lg-radius-md)',
                  background: 'rgba(80, 200, 120, 0.15)',
                  border: '1px solid rgba(80, 200, 120, 0.3)',
                  marginBottom: 'var(--lg-space-4)',
                }}
                role="alert"
              >
                <p className="lg-text-sm" style={{ color: 'rgba(80, 200, 120, 0.9)' }}>
                  {updateSuccess}
                </p>
              </div>
            )}

            {/* Error message */}
            {updateError && !isUpdating && (
              <div
                style={{
                  padding: 'var(--lg-space-3)',
                  borderRadius: 'var(--lg-radius-md)',
                  background: 'rgba(255, 80, 80, 0.15)',
                  border: '1px solid rgba(255, 80, 80, 0.3)',
                  marginBottom: 'var(--lg-space-4)',
                }}
                role="alert"
              >
                <p className="lg-text-sm" style={{ color: 'rgba(255, 120, 120, 0.9)' }}>
                  Ошибка: {updateError}
                </p>
              </div>
            )}

            {/* Close button */}
            {!isUpdating && (
              <button
                className="lg-btn lg-btn--block"
                onClick={handleCloseUpdateDialog}
                autoFocus
                aria-label="Закрыть диалог обновления"
              >
                Закрыть
              </button>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
