/**
 * Shared TypeScript types matching the Rust backend models.
 */

export interface Download {
  id: number;
  video_id: number;
  status: string;
  quality: string;
  format: string;
  file_path: string | null;
  file_size_bytes: number | null;
  progress_percent: number;
  error_message: string | null;
  started_at: string | null;
  completed_at: string | null;
  created_at: string;
}

export interface Playlist {
  id: number;
  youtube_id: string;
  title: string;
  description: string | null;
  channel_name: string | null;
  thumbnail_url: string | null;
  video_count: number;
  created_at: string;
  updated_at: string;
}

export interface Video {
  id: number;
  youtube_id: string;
  playlist_id: number | null;
  title: string;
  channel_name: string | null;
  duration_seconds: number | null;
  thumbnail_url: string | null;
  page_url: string;
  created_at: string;
  updated_at: string;
}

export type ViewId = 'download' | 'playlists' | 'library' | 'settings';

export type DownloadFormat = 'mp4' | 'mp3' | 'webm';

export type DownloadQuality = 'best' | '1080p' | '720p' | '480p';

export type Mp3Bitrate = '128' | '192' | '256' | '320';

export interface DownloadProgress {
  download_id: number;
  percent: number;
  speed: string;
}

export interface DownloadComplete {
  download_id: number;
  file_path: string;
  file_size: number | null;
}

export interface DownloadResult {
  download_id: number;
  video_id: number;
  status: string;
}

export interface VideoInfo {
  title: string;
  channel: string | null;
  duration_seconds: number | null;
  thumbnail_url: string | null;
}

export interface DownloadError {
  download_id: number;
  error: string;
}

export interface SyncResult {
  new_videos_found: number;
  total_in_playlist: number;
  already_downloaded: number;
  downloads_started: number;
  message: string;
}

export interface SyncComplete {
  playlist_id: number;
  result: SyncResult;
}

export interface YtDlpUpdateProgress {
  percent: number;
  downloaded_mb: number;
  speed_mb_s: number;
  eta_seconds: number;
  status: string;
}

export interface YtDlpUpdateCheck {
  current_version: string;
  latest_version: string;
  update_available: boolean;
}
