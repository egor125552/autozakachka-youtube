import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { Download, Playlist, DownloadResult, DownloadProgress, DownloadComplete, VideoInfo, DownloadError, SyncResult, SyncComplete, YtDlpUpdateProgress } from '../types';

/**
 * Type-safe wrapper for Tauri invoke commands.
 */

export async function downloadVideo(
  url: string,
  format: string,
  quality: string,
  subtitles: boolean,
  bitrate?: string,
): Promise<Download> {
  return invoke<Download>('download_video', { url, format, quality, subtitles, bitrate: bitrate ?? null });
}

export async function downloadPlaylist(
  url: string,
  format: string,
  quality: string,
  subtitles: boolean,
  bitrate?: string,
): Promise<DownloadResult> {
  return invoke<DownloadResult>('download_playlist', { url, format, quality, subtitles, bitrate: bitrate ?? null });
}

export async function getAllDownloads(): Promise<Download[]> {
  return invoke<Download[]>('get_all_downloads');
}

export async function cancelDownload(download_id: number): Promise<void> {
  return invoke('cancel_download', { download_id });
}

export async function deleteDownload(id: number): Promise<void> {
  return invoke('delete_download', { id });
}

export async function getAllPlaylists(): Promise<Playlist[]> {
  return invoke<Playlist[]>('get_all_playlists');
}

export async function syncPlaylist(playlist_id: number): Promise<SyncResult> {
  return invoke<SyncResult>('sync_playlist', { playlist_id });
}

export async function deletePlaylist(id: number): Promise<void> {
  return invoke('delete_playlist', { id });
}

export async function toggleAutoSync(playlist_id: number, enabled: boolean): Promise<void> {
  return invoke('toggle_auto_sync', { playlist_id, enabled });
}

export async function getAutoSyncInterval(): Promise<number> {
  return invoke<number>('get_auto_sync_interval');
}

export async function setAutoSyncInterval(minutes: number): Promise<void> {
  return invoke('set_auto_sync_interval', { minutes });
}

export async function getDownloadFolder(): Promise<string> {
  return invoke<string>('get_download_folder');
}

export async function openDownloadFolder(): Promise<void> {
  return invoke('open_download_folder');
}

export async function getDefaultFormat(): Promise<string> {
  return invoke<string>('get_default_format');
}

export async function setDefaultFormat(format: string): Promise<void> {
  return invoke('set_default_format', { format });
}

export async function getAutoSync(): Promise<boolean> {
  return invoke<boolean>('get_auto_sync');
}

export async function setAutoSync(enabled: boolean): Promise<void> {
  return invoke('set_auto_sync', { enabled });
}

export async function getDefaultMp3Bitrate(): Promise<string> {
  return invoke<string>('get_default_mp3_bitrate');
}

export async function setDefaultMp3Bitrate(bitrate: string): Promise<void> {
  return invoke('set_default_mp3_bitrate', { bitrate });
}

export async function getMcpServerStatus(): Promise<boolean> {
  return invoke<boolean>('get_mcp_server_status');
}

export async function getDefaultSubtitles(): Promise<boolean> {
  return invoke<boolean>('get_default_subtitles');
}

export async function setDefaultSubtitles(enabled: boolean): Promise<void> {
  return invoke('set_default_subtitles', { enabled });
}

/**
 * Listen for download progress events from the Tauri backend.
 */
export function onDownloadProgress(
  callback: (progress: DownloadProgress) => void,
): Promise<() => void> {
  return listen<DownloadProgress>('download-progress', (event) => {
    callback(event.payload);
  });
}

/**
 * Listen for download completion events from the Tauri backend.
 */
export function onDownloadComplete(
  callback: (payload: DownloadComplete) => void,
): Promise<() => void> {
  return listen<DownloadComplete>('download-complete', (event) => {
    callback(event.payload);
  });
}

// ---------------------------------------------------------------------------
// Cookie settings
// ---------------------------------------------------------------------------

export async function getCookiesEnabled(): Promise<boolean> {
  return invoke<boolean>('get_cookies_enabled');
}

export async function setCookiesEnabled(enabled: boolean): Promise<void> {
  return invoke('set_cookies_enabled', { enabled });
}

export async function getCookieBrowser(): Promise<string> {
  return invoke<string>('get_cookie_browser');
}

export async function setCookieBrowser(browser: string): Promise<void> {
  return invoke('set_cookie_browser', { browser });
}

export async function loadCookies(browser: string): Promise<string> {
  return invoke<string>('load_cookies', { browser });
}

export async function getCookiesFilePath(): Promise<string | null> {
  return invoke<string | null>('get_cookies_file_path');
}

export async function setCookiesFilePath(path: string): Promise<void> {
  return invoke('set_cookies_file_path', { path });
}

/**
 * Fetch video info (title, channel, duration, thumbnail) from a YouTube URL
 * without downloading. Uses yt-dlp --dump-json under the hood.
 */
export async function fetchVideoInfo(url: string): Promise<VideoInfo> {
  return invoke<VideoInfo>('fetch_video_info', { url });
}

/**
 * Retry a failed download by its ID. Re-downloads with the same format/quality.
 */
export async function retryDownload(download_id: number): Promise<Download> {
  return invoke<Download>('retry_download', { download_id });
}

/**
 * Listen for download error events from the Tauri backend.
 */
export function onDownloadError(
  callback: (payload: DownloadError) => void,
): Promise<() => void> {
  return listen<DownloadError>('download-error', (event) => {
    callback(event.payload);
  });
}

/**
 * Listen for sync completion events from the Tauri backend.
 */
export function onSyncComplete(
  callback: (payload: SyncComplete) => void,
): Promise<() => void> {
  return listen<SyncComplete>('sync-complete', (event) => {
    callback(event.payload);
  });
}

/**
 * Resume all interrupted downloads (pending/downloading from a previous session).
 * Returns the count of downloads that were resumed.
 */
export async function resumePendingDownloads(): Promise<number> {
  return invoke<number>('resume_pending_downloads');
}

// ---------------------------------------------------------------------------
// yt-dlp update
// ---------------------------------------------------------------------------

/**
 * Get the current installed yt-dlp version string.
 */
export async function checkYtDlpVersion(): Promise<string> {
  return invoke<string>('check_yt_dlp_version');
}

/**
 * Check if a newer version of yt-dlp is available on PyPI.
 * Returns current version, latest version, and whether update is available.
 */
export async function checkYtDlpUpdateAvailable(): Promise<{
  current_version: string;
  latest_version: string;
  update_available: boolean;
}> {
  return invoke('check_yt_dlp_update_available');
}

/**
 * Update yt-dlp to the latest version via pip3 install -U.
 * Emits 'yt-dlp-update-progress' events during the process.
 * Returns the new version string on success.
 */
export async function updateYtDlp(): Promise<string> {
  return invoke<string>('update_yt_dlp');
}

/**
 * Listen for yt-dlp update progress events from the Tauri backend.
 */
export function onYtDlpUpdateProgress(
  callback: (progress: YtDlpUpdateProgress) => void,
): Promise<() => void> {
  return listen<YtDlpUpdateProgress>('yt-dlp-update-progress', (event) => {
    callback(event.payload);
  });
}
