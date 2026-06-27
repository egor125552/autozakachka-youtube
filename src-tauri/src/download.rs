use crate::db::models::{Download, NewDownload, NewPlaylist, NewVideo, Playlist, Setting, Video};
use crate::db::Database;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::AsyncBufReadExt;
use std::process::Stdio;

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadResult {
    pub download_id: i64,
    pub video_id: i64,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadProgress {
    pub download_id: i64,
    pub percent: f64,
    pub speed: String,
    pub eta: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadComplete {
    pub download_id: i64,
    pub file_path: String,
    pub file_size: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadError {
    pub download_id: i64,
    pub error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncResult {
    pub new_videos_found: usize,
    pub total_in_playlist: usize,
    pub already_downloaded: usize,
    pub downloads_started: usize,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncComplete {
    pub playlist_id: i64,
    pub result: SyncResult,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoInfo {
    pub title: String,
    pub channel: Option<String>,
    pub duration_seconds: Option<i64>,
    pub thumbnail_url: Option<String>,
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn output_dir() -> PathBuf {
    dirs::download_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("autozakachka")
}

fn extract_video_id(url: &str) -> Option<String> {
    let url = url.trim();

    // Plain video ID (11 chars, alphanumeric + _ -)
    if url.len() == 11 && url.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return Some(url.to_string());
    }

    // Strip common protocol/www prefixes for flexible matching
    let url_clean = url
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_start_matches("www.");

    // youtu.be/ID
    if let Some(id) = url_clean.strip_prefix("youtu.be/") {
        return Some(id.split('/').next().unwrap_or(id).to_string());
    }

    // youtube.com/watch?v=ID
    if let Some(q) = url.split('?').nth(1) {
        for param in q.split('&') {
            if let Some((key, value)) = param.split_once('=') {
                if key == "v" {
                    return Some(value.to_string());
                }
            }
        }
    }

    // youtube.com/embed/ID
    if let Some(rest) = url_clean.strip_prefix("youtube.com/embed/") {
        return Some(rest.split('/').next().unwrap_or(rest).to_string());
    }

    // youtube.com/shorts/ID
    if let Some(rest) = url_clean.strip_prefix("youtube.com/shorts/") {
        return Some(rest.split('/').next().unwrap_or(rest).to_string());
    }

    None
}

fn extract_playlist_id(url: &str) -> Option<String> {
    let url = url.trim();

    if let Some(q) = url.split('?').nth(1) {
        for param in q.split('&') {
            if let Some((key, value)) = param.split_once('=') {
                if key == "list" {
                    return Some(value.to_string());
                }
            }
        }
    }

    // Plain playlist ID
    if url.starts_with("PL") || url.starts_with("FL") || url.starts_with("UU") {
        return Some(url.to_string());
    }

    None
}

fn format_args(format: &str, quality: &str, bitrate: Option<&str>) -> Vec<String> {
    // Common args for all formats — remote components for JS challenge solving
    let mut common = vec![
        "--remote-components".into(),
        "ejs:github".into(),
    ];

    match format {
        "mp3" => {
            let bitrate_val = bitrate.unwrap_or("192");
            common.extend([
                "-f".into(),
                "bestaudio".into(),
                "--extract-audio".into(),
                "--audio-format".into(),
                "mp3".into(),
                "--audio-quality".into(),
                format!("{bitrate_val}k"),
            ]);
            common
        }
        "webm" => {
            common.extend([
                "-f".into(),
                "bestvideo+bestaudio/best".into(),
                "--merge-output-format".into(),
                "webm".into(),
            ]);
            common
        }
        "mp4" | _ => {
            let quality_arg = match quality {
                "1080p" => "bestvideo[height<=1080][ext=mp4]+bestaudio[ext=m4a]/best[height<=1080]",
                "720p" => "bestvideo[height<=720][ext=mp4]+bestaudio[ext=m4a]/best[height<=720]",
                "480p" => "bestvideo[height<=480][ext=mp4]+bestaudio[ext=m4a]/best[height<=480]",
                _ => "bestvideo[ext=mp4]+bestaudio[ext=m4a]/best[ext=mp4]/best",
            };
            common.extend([
                "-f".into(),
                quality_arg.into(),
                "--merge-output-format".into(),
                "mp4".into(),
            ]);
            common
        }
    }
}

/// Build cookie-related yt-dlp args from DB settings.
/// Returns ["--cookies-from-browser", "<browser>"] or ["--cookies", "<path>"] or empty vec if disabled.
fn cookie_args_from_settings(conn: &rusqlite::Connection) -> Vec<String> {
    let enabled = Setting::get_bool(conn, "cookies_enabled")
        .unwrap_or(None)
        .unwrap_or(false);
    if !enabled {
        log::info!("[cookies] Cookies выключены");
        return vec![];
    }
    // Check if user provided a manual cookies.txt file path
    if let Ok(Some(path)) = Setting::get(conn, "cookies_file_path") {
        if !path.is_empty() && std::path::Path::new(&path).exists() {
            log::info!("[cookies] Используем файл: {path}");
            return vec!["--cookies".into(), path];
        } else {
            log::info!("[cookies] Файл не найден: {path}");
        }
    }
    // Otherwise use browser cookies
    let browser = Setting::get(conn, "cookie_browser")
        .unwrap_or(None)
        .unwrap_or_else(|| "chrome".to_string());
    log::info!("[cookies] Используем браузер: {browser}");
    match browser.as_str() {
        "chrome" | "firefox" | "safari" | "brave" | "edge" | "opera" => {
            vec!["--cookies-from-browser".into(), browser]
        }
        _ => vec![],
    }
}

/// Build cookie-related yt-dlp args for the dump-json info fetch.
fn cookie_args_for_info(conn: &rusqlite::Connection) -> Vec<String> {
    cookie_args_from_settings(conn)
}

fn parse_progress_line(line: &str) -> Option<(f64, String, String)> {
    // [download]  42.5% of  123.45MiB at  2.34MiB/s ETA 00:30
    if !line.contains("[download]") {
        return None;
    }

    let percent = line
        .split_whitespace()
        .find(|s| s.ends_with('%'))
        .and_then(|s| s.trim_end_matches('%').parse::<f64>().ok())?;

    let speed = line
        .split(" at ")
        .nth(1)
        .and_then(|s| s.split_whitespace().next())
        .unwrap_or("--")
        .to_string();

    let eta = line
        .split("ETA ")
        .nth(1)
        .unwrap_or("--")
        .trim()
        .to_string();

    Some((percent, speed, eta))
}

/// Thread-safe map of active download_id -> child process for cancellation.
fn active_downloads() -> &'static Arc<Mutex<HashMap<i64, tokio::process::Child>>> {
    static INSTANCE: OnceLock<Arc<Mutex<HashMap<i64, tokio::process::Child>>>> = OnceLock::new();
    INSTANCE.get_or_init(|| Arc::new(Mutex::new(HashMap::new())))
}

/// Get the bundled yt-dlp binary path.
/// Checks resource_dir first (production), then src-tauri/bin/ (dev mode).
fn yt_dlp_binary_path(app: &AppHandle) -> Result<PathBuf, String> {
    #[cfg(target_os = "macos")]
    let bin_name = "yt-dlp-aarch64-apple-darwin";
    #[cfg(target_os = "windows")]
    let bin_name = "yt-dlp-x86_64-pc-windows-msvc.exe";
    #[cfg(target_os = "linux")]
    let bin_name = "yt-dlp-x86_64-unknown-linux-gnu";

    // 1. Try resource_dir (production / tauri build)
    if let Ok(resource_dir) = app.path().resource_dir() {
        let path = resource_dir.join("bin").join(bin_name);
        if path.exists() {
            return Ok(path);
        }
    }

    // 2. Fallback: look next to src-tauri/ (dev mode with `cargo run`)
    if let Ok(resource_dir) = app.path().resource_dir() {
        // resource_dir is .../target/{debug,release}/ — go up to project root
        if let Some(project_root) = resource_dir.parent().and_then(|p| p.parent()) {
            let path = project_root.join("src-tauri").join("bin").join(bin_name);
            if path.exists() {
                return Ok(path);
            }
        }
    }

    // 3. Fallback: look relative to the executable (works in most dev layouts)
    if let Some(exe_dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf())) {
        // Try sibling bin/
        let path = exe_dir.join("bin").join(bin_name);
        if path.exists() {
            return Ok(path);
        }
    }

    Err(format!(
        "Бинарник yt-dlp не найден. Положи его в src-tauri/bin/{}",
        bin_name
    ))
}

/// Create a tokio::process::Command pre-configured to run the bundled yt-dlp.
fn yt_dlp_command(app: &AppHandle) -> Result<tokio::process::Command, String> {
    let path = yt_dlp_binary_path(app)?;
    Ok(tokio::process::Command::new(path))
}

/// Return the GitHub release download URL for the current platform's yt-dlp binary.
fn yt_dlp_download_url() -> &'static str {
    #[cfg(target_os = "macos")]
    {
        "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_macos"
    }
    #[cfg(target_os = "windows")]
    {
        "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe"
    }
    #[cfg(target_os = "linux")]
    {
        "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp"
    }
}

/// Return the filename used for the bundled binary on the current platform.
fn yt_dlp_bin_filename() -> &'static str {
    #[cfg(target_os = "macos")]
    {
        "yt-dlp-aarch64-apple-darwin"
    }
    #[cfg(target_os = "windows")]
    {
        "yt-dlp-x86_64-pc-windows-msvc.exe"
    }
    #[cfg(target_os = "linux")]
    {
        "yt-dlp-x86_64-unknown-linux-gnu"
    }
}

/// Parse common yt-dlp errors into user-friendly Russian messages.
fn categorize_ytdlp_error(raw: &str) -> String {
    let lower = raw.to_lowercase();
    if lower.contains("video unavailable") || lower.contains("not available") {
        "Видео недоступно".to_string()
    } else if lower.contains("private video") {
        "Видео является приватным".to_string()
    } else if lower.contains("age-restricted") || lower.contains("age restricted")
        || lower.contains("confirm your age")
    {
        "Видео с ограничением по возрасту (включите cookies в настройках)".to_string()
    } else if lower.contains("network") || lower.contains("timed out")
        || lower.contains("connection refused") || lower.contains("resolve")
        || lower.contains("errno") && lower.contains("connection")
    {
        "Ошибка сети. Проверьте подключение к интернету".to_string()
    } else if lower.contains("permission denied") || lower.contains("403")
        || lower.contains("forbidden")
    {
        "Нет прав для доступа к видео".to_string()
    } else if lower.contains("sign in to confirm") || lower.contains("login")
        || lower.contains("sign in")
    {
        "Требуется авторизация (включите cookies в настройках)".to_string()
    } else if lower.contains("no space left") || lower.contains("disk full") {
        "Недостаточно места на диске".to_string()
    } else {
        // Show raw error but trimmed to avoid huge messages
        let trimmed = raw.trim();
        if trimmed.len() > 300 {
            format!("{}...", &trimmed[..300])
        } else if trimmed.is_empty() {
            "Неизвестная ошибка yt-dlp".to_string()
        } else {
            trimmed.to_string()
        }
    }
}

// ---------------------------------------------------------------------------
// Tauri Commands
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn download_video(
    url: String,
    format: String,
    quality: String,
    subtitles: bool,
    bitrate: Option<String>,
    db: tauri::State<'_, Database>,
    app: AppHandle,
) -> Result<Download, String> {
    let video_id_str = extract_video_id(&url).ok_or_else(|| {
        let msg = format!("Не удалось извлечь ID видео из URL: {url}");
        log::error!("{msg}");
        msg
    })?;

    // Fetch video info with yt-dlp --dump-json (with cookies if enabled)
    let info_cookie_args = {
        let conn = db.conn();
        cookie_args_for_info(&conn)
    };
    let mut info_args: Vec<String> = vec!["--dump-json".into(), "--no-download".into()];
    info_args.extend(info_cookie_args);
    info_args.push(url.clone());
    let info_output = yt_dlp_command(&app)?
        .args(&info_args)
        .output()
        .await
        .map_err(|e| format!("Не удалось запустить yt-dlp: {e}"))?;

    if !info_output.status.success() {
        let stderr = String::from_utf8_lossy(&info_output.stderr);
        return Err(format!("yt-dlp ошибка: {stderr}"));
    }

    let info: serde_json::Value = serde_json::from_slice(&info_output.stdout)
        .map_err(|e| format!("Ошибка парсинга информации о видео: {e}"))?;

    let title = info["title"].as_str().unwrap_or("Неизвестное видео").to_string();
    let channel = info["uploader"].as_str().map(|s| s.to_string());
    let duration = info["duration"].as_i64();
    let thumbnail = info["thumbnail"].as_str().map(|s| s.to_string());
    let page_url = format!("https://www.youtube.com/watch?v={video_id_str}");

    // Insert video record
    let video_db_id = {
        let conn = db.conn();
        let new_video = NewVideo {
            youtube_id: video_id_str.clone(),
            playlist_id: None,
            title: title.clone(),
            channel_name: channel,
            duration_seconds: duration,
            thumbnail_url: thumbnail,
            page_url,
        };
        Video::insert(&conn, &new_video)
            .map_err(|e| format!("Ошибка сохранения видео в БД: {e}"))?
    };

    // Insert download record
    let download_db_id = {
        let conn = db.conn();
        let new_dl = NewDownload {
            video_id: video_db_id,
            quality: quality.clone(),
            format: format.clone(),
        };
        Download::insert(&conn, &new_dl)
            .map_err(|e| format!("Ошибка создания записи загрузки: {e}"))?
    };

    // Spawn download task
    let db_path = {
        let conn = db.conn();
        // We'll pass the app handle and use it to reopen DB in the task
        drop(conn);
        // Get the app data dir for DB path
        app.path()
            .app_data_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join("autozakachka.db")
    };

    let app_clone = app.clone();
    tokio::spawn(async move {
        // BUG 1 FIX: Proper error handling instead of expect() panic
        let task_db = match Database::new(&db_path) {
            Ok(db) => db,
            Err(e) => {
                let err_msg = format!("Failed to open DB in download task: {e}");
                log::error!("{err_msg}");
                let _ = app_clone.emit(
                    "download-error",
                    DownloadError {
                        download_id: download_db_id,
                        error: err_msg,
                    },
                );
                return;
            }
        };

        // Update status to downloading
        {
            let conn = task_db.conn();
            if let Err(e) = Download::set_status(&conn, download_db_id, "downloading") {
                log::error!("Failed to update download status: {e}");
            }
        }

        // Build output path
        let dir = output_dir();
        let _ = std::fs::create_dir_all(&dir);

        let output_template = dir.join("%(title)s.%(ext)s").to_string_lossy().to_string();

        let bitrate_clone = bitrate.clone();
        let mut args = format_args(&format, &quality, bitrate_clone.as_deref());
        // Inject cookies from browser if enabled
        let dl_cookie_args = {
            let conn = task_db.conn();
            cookie_args_from_settings(&conn)
        };
        args.extend(dl_cookie_args);
        args.push("--newline".into());
        args.push("--progress".into());
        args.push("-o".into());
        args.push(output_template);
        if subtitles {
            args.push("--write-subs".into());
            args.push("--sub-langs".into());
            args.push("ru,en,auto".into());
        }
        args.push(url.clone());

        // Spawn with piped stdout AND stderr for real-time progress + error capture
        let ytdlp_path = match yt_dlp_binary_path(&app_clone) {
            Ok(p) => p,
            Err(e) => {
                let conn = task_db.conn();
                let _ = Download::set_status(&conn, download_db_id, "failed");
                let _ = Download::set_result(&conn, download_db_id, None, None, Some(&e));
                let _ = app_clone.emit(
                    "download-error",
                    DownloadError {
                        download_id: download_db_id,
                        error: e,
                    },
                );
                return;
            }
        };
        let mut child = match tokio::process::Command::new(ytdlp_path)
            .args(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        {
            Ok(child) => child,
            Err(e) => {
                let err_msg = format!("Ошибка запуска yt-dlp: {e}");
                let conn = task_db.conn();
                let _ = Download::set_status(&conn, download_db_id, "failed");
                let _ = Download::set_result(&conn, download_db_id, None, None, Some(&err_msg));
                let _ = app_clone.emit(
                    "download-error",
                    DownloadError {
                        download_id: download_db_id,
                        error: err_msg,
                    },
                );
                return;
            }
        };

        let stdout = child.stdout.take().expect("stdout was piped");
        let stderr = child.stderr.take().expect("stderr was piped");

        // Register child for cancellation
        active_downloads().lock().unwrap().insert(download_db_id, child);

        // Read stdout line by line for real-time progress
        let reader = tokio::io::BufReader::new(stdout);
        let mut lines = reader.lines();

        // Collect stderr in background for error reporting
        let stderr_reader = tokio::io::BufReader::new(stderr);
        let mut stderr_lines = stderr_reader.lines();
        let mut stderr_buf = String::new();

        let mut last_destination = String::new();
        let mut merger_destination = String::new();

        loop {
            tokio::select! {
                line = lines.next_line() => {
                    match line {
                        Ok(Some(line)) => {
                            if let Some((percent, speed, eta)) = parse_progress_line(&line) {
                                let _ = app_clone.emit(
                                    "download-progress",
                                    DownloadProgress {
                                        download_id: download_db_id,
                                        percent,
                                        speed,
                                        eta,
                                    },
                                );
                            }
                            if line.contains("[download] Destination:") {
                                if let Some((_, path)) = line.split_once("Destination: ") {
                                    last_destination = path.trim().to_string();
                                }
                            }
                            if line.contains("[Merger] Merging formats into") {
                                if let Some(rest) = line.split_once("[Merger] Merging formats into \"") {
                                    if let Some(path) = rest.1.strip_suffix('"') {
                                        merger_destination = path.trim().to_string();
                                    }
                                }
                            }
                        }
                        Ok(None) => break, // stdout closed
                        Err(_) => break,
                    }
                }
                line = stderr_lines.next_line() => {
                    if let Ok(Some(line)) = line {
                        if !line.trim().is_empty() {
                            stderr_buf.push_str(&line);
                            stderr_buf.push('\n');
                        }
                    }
                }
            }
        }

        // Drain any remaining stderr
        while let Ok(Some(line)) = stderr_lines.next_line().await {
            if !line.trim().is_empty() {
                stderr_buf.push_str(&line);
                stderr_buf.push('\n');
            }
        }

        // Remove from active downloads and get exit status
        let child = {
            let mut map = active_downloads().lock().unwrap();
            map.remove(&download_db_id)
        };
        let status = if let Some(mut child) = child {
            child.wait().await
        } else {
            // Process was cancelled — don't touch DB, cancel_download already handled it
            return;
        };

        match status {
            Ok(exit_status) if exit_status.success() => {
                let file_path = if !merger_destination.is_empty() {
                    merger_destination
                } else if !last_destination.is_empty() {
                    last_destination
                } else {
                    String::new()
                };

                let file_size = if !file_path.is_empty() {
                    std::fs::metadata(&file_path).ok().map(|m| m.len() as i64)
                } else {
                    None
                };

                let conn = task_db.conn();
                let _ = Download::set_status(&conn, download_db_id, "completed");
                let _ = Download::set_result(
                    &conn,
                    download_db_id,
                    Some(&file_path),
                    file_size,
                    None,
                );

                let _ = app_clone.emit(
                    "download-complete",
                    DownloadComplete {
                        download_id: download_db_id,
                        file_path,
                        file_size,
                    },
                );
            }
            Ok(_) => {
                let err_msg = if !stderr_buf.trim().is_empty() {
                    categorize_ytdlp_error(&stderr_buf)
                } else {
                    "yt-dlp завершился с ошибкой".to_string()
                };
                let conn = task_db.conn();
                let _ = Download::set_status(&conn, download_db_id, "failed");
                let _ = Download::set_result(&conn, download_db_id, None, None, Some(&err_msg));
                let _ = app_clone.emit(
                    "download-error",
                    DownloadError {
                        download_id: download_db_id,
                        error: err_msg,
                    },
                );
            }
            Err(e) => {
                let err_msg = format!("Ошибка ожидания yt-dlp: {e}");
                let conn = task_db.conn();
                let _ = Download::set_status(&conn, download_db_id, "failed");
                let _ = Download::set_result(&conn, download_db_id, None, None, Some(&err_msg));
                let _ = app_clone.emit(
                    "download-error",
                    DownloadError {
                        download_id: download_db_id,
                        error: err_msg,
                    },
                );
            }
        }
    });

    // Return the full Download record
    let conn = db.conn();
    Download::get_by_id(&conn, download_db_id)
        .map_err(|e| format!("Ошибка получения загрузки: {e}"))?
        .ok_or_else(|| "Загрузка не найдена после создания".to_string())
}

#[tauri::command]
pub async fn download_playlist(
    url: String,
    format: String,
    quality: String,
    subtitles: bool,
    bitrate: Option<String>,
    db: tauri::State<'_, Database>,
    app: AppHandle,
) -> Result<DownloadResult, String> {
    let playlist_yt_id = extract_playlist_id(&url).ok_or_else(|| {
        format!("Не удалось извлечь ID плейлиста из URL: {url}")
    })?;

    // Fetch playlist info (with cookies if enabled)
    let info_cookie_args = {
        let conn = db.conn();
        cookie_args_for_info(&conn)
    };
    let mut info_args: Vec<String> = vec![
        "--flat-playlist".into(),
        "--dump-json".into(),
        "--no-download".into(),
    ];
    info_args.extend(info_cookie_args);
    info_args.push(url.clone());
    let info_output = yt_dlp_command(&app)?
        .args(&info_args)
        .output()
        .await
        .map_err(|e| format!("Не удалось запустить yt-dlp: {e}"))?;

    if !info_output.status.success() {
        let stderr = String::from_utf8_lossy(&info_output.stderr);
        return Err(format!("yt-dlp ошибка: {stderr}"));
    }

    let stdout = String::from_utf8_lossy(&info_output.stdout);
    let mut playlist_title = "Плейлист".to_string();
    let mut playlist_channel = None;
    let mut video_entries: Vec<serde_json::Value> = Vec::new();

    for line in stdout.lines() {
        if line.trim().is_empty() {
            continue;
        }
        if let Ok(entry) = serde_json::from_str::<serde_json::Value>(line) {
            // First entry with playlist metadata
            if let Some(t) = entry["playlist_title"].as_str() {
                playlist_title = t.to_string();
            }
            if let Some(c) = entry["uploader"].as_str() {
                if playlist_channel.is_none() {
                    playlist_channel = Some(c.to_string());
                }
            }
            video_entries.push(entry);
        }
    }

    // Insert or reuse playlist record
    let playlist_db_id = {
        let conn = db.conn();
        // Check if playlist already exists
        match Playlist::get_by_youtube_id(&conn, &playlist_yt_id) {
            Ok(Some(existing)) => {
                log::info!("Плейлист '{}' уже существует (id={}), обновляем", existing.title, existing.id);
                // Update metadata
                let _ = Playlist::update(&conn, existing.id, &playlist_title, None);
                existing.id
            }
            Ok(None) => {
                let new_pl = NewPlaylist {
                    youtube_id: playlist_yt_id,
                    title: playlist_title.clone(),
                    description: None,
                    channel_name: playlist_channel,
                    thumbnail_url: None,
                    video_count: video_entries.len() as i64,
                };
                Playlist::insert(&conn, &new_pl)
                    .map_err(|e| format!("Ошибка сохранения плейлиста: {e}"))?
            }
            Err(e) => return Err(format!("Ошибка проверки плейлиста: {e}")),
        }
    };

    // Insert video records — skip already existing videos
    let mut video_db_ids: Vec<i64> = Vec::new();
    {
        let conn = db.conn();
        // Get existing video IDs for this playlist to avoid duplicates
        let existing_ids: HashSet<String> = Video::list_youtube_ids_by_playlist(&conn, playlist_db_id)
            .unwrap_or_default()
            .into_iter()
            .collect();

        for entry in &video_entries {
            let yt_id = entry["id"].as_str().unwrap_or("unknown");
            // Skip videos we already know about
            if existing_ids.contains(yt_id) {
                log::info!("Видео {yt_id} уже существует в плейлисте, пропускаем");
                continue;
            }
            let title = entry["title"].as_str().unwrap_or("Неизвестное видео");
            let channel = entry["uploader"].as_str().map(|s| s.to_string());
            let duration = entry["duration"].as_i64();
            let page_url = format!("https://www.youtube.com/watch?v={yt_id}");

            let new_video = NewVideo {
                youtube_id: yt_id.to_string(),
                playlist_id: Some(playlist_db_id),
                title: title.to_string(),
                channel_name: channel,
                duration_seconds: duration,
                thumbnail_url: None,
                page_url,
            };
            match Video::insert(&conn, &new_video) {
                Ok(id) => video_db_ids.push(id),
                Err(e) => {
                    log::warn!("Ошибка сохранения видео {yt_id}: {e}");
                }
            }
        }
    }

    // Create download records for all videos
    let mut download_ids: Vec<i64> = Vec::new();
    {
        let conn = db.conn();
        for &vid in &video_db_ids {
            let new_dl = NewDownload {
                video_id: vid,
                quality: quality.clone(),
                format: format.clone(),
            };
            if let Ok(dl_id) = Download::insert(&conn, &new_dl) {
                download_ids.push(dl_id);
            }
        }
    }

    let first_dl_id = download_ids.first().copied().unwrap_or(0);
    let first_video_id = video_db_ids.first().copied().unwrap_or(0);

    // Spawn sequential downloads
    let db_path = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("autozakachka.db");

    let app_clone = app.clone();
    tokio::spawn(async move {
        // BUG 1 FIX: Proper error handling instead of expect() panic
        let task_db = match Database::new(&db_path) {
            Ok(db) => db,
            Err(e) => {
                log::error!("Failed to open DB in playlist download task: {e}");
                return;
            }
        };

        for (i, &dl_id) in download_ids.iter().enumerate() {
            // Get video URL
            let (video_url, vid_title) = {
                let conn = task_db.conn();
                if let Ok(Some(dl)) = Download::get_by_id(&conn, dl_id) {
                    if let Ok(Some(vid)) =
                        crate::db::models::Video::get_by_id(&conn, dl.video_id)
                    {
                        (
                            vid.page_url,
                            vid.title,
                        )
                    } else {
                        // FIX: Mark download as failed when video record not found
                        let err_msg = format!("Video record not found for download {dl_id}");
                        let _ = Download::set_status(&conn, dl_id, "failed");
                        let _ = Download::set_result(&conn, dl_id, None, None, Some(&err_msg));
                        continue;
                    }
                } else {
                    // FIX: Mark download as failed when download record not found
                    let err_msg = format!("Download record {dl_id} not found");
                    let _ = Download::set_status(&conn, dl_id, "failed");
                    let _ = Download::set_result(&conn, dl_id, None, None, Some(&err_msg));
                    continue;
                }
            };

            log::info!(
                "Downloading {}/{}: {}",
                i + 1,
                download_ids.len(),
                vid_title
            );

            let dir = output_dir();
            let _ = std::fs::create_dir_all(&dir);
            let output_template =
                dir.join("%(title)s.%(ext)s").to_string_lossy().to_string();

            let bitrate_clone = bitrate.clone();
            let mut args = format_args(&format, &quality, bitrate_clone.as_deref());
            // Inject cookies from browser if enabled
            let dl_cookie_args = {
                let conn = task_db.conn();
                cookie_args_from_settings(&conn)
            };
            args.extend(dl_cookie_args);
            args.push("--newline".into());
            args.push("--progress".into());
            args.push("-o".into());
            args.push(output_template);
            if subtitles {
                args.push("--write-subs".into());
                args.push("--sub-langs".into());
                args.push("ru,en,auto".into());
            }
            args.push(video_url);

            // Update status
            {
                let conn = task_db.conn();
                if let Err(e) = Download::set_status(&conn, dl_id, "downloading") {
                    log::error!("Failed to update download status: {e}");
                }
            }

            // Spawn with piped stdout and stderr for real-time progress + error capture
            let ytdlp_path = match yt_dlp_binary_path(&app_clone) {
                Ok(p) => p,
                Err(e) => {
                    let conn = task_db.conn();
                    let _ = Download::set_status(&conn, dl_id, "failed");
                    let _ = Download::set_result(&conn, dl_id, None, None, Some(&e));
                    let _ = app_clone.emit(
                        "download-error",
                        DownloadError {
                            download_id: dl_id,
                            error: e,
                        },
                    );
                    continue;
                }
            };
            let mut child = match tokio::process::Command::new(ytdlp_path)
                .args(&args)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
            {
                Ok(child) => child,
                Err(e) => {
                    let err_msg = format!("Ошибка запуска: {e}");
                    let conn = task_db.conn();
                    let _ = Download::set_status(&conn, dl_id, "failed");
                    let _ = Download::set_result(
                        &conn,
                        dl_id,
                        None,
                        None,
                        Some(&err_msg),
                    );
                    let _ = app_clone.emit(
                        "download-error",
                        DownloadError {
                            download_id: dl_id,
                            error: err_msg,
                        },
                    );
                    continue;
                }
            };

            let stdout = child.stdout.take().expect("stdout was piped");
            let stderr = child.stderr.take().expect("stderr was piped");

            // Register for cancellation
            active_downloads().lock().unwrap().insert(dl_id, child);

            // Read stdout line by line for real-time progress
            let reader = tokio::io::BufReader::new(stdout);
            let mut lines = reader.lines();

            let stderr_reader = tokio::io::BufReader::new(stderr);
            let mut stderr_lines = stderr_reader.lines();
            let mut stderr_buf = String::new();

            let mut last_destination = String::new();
            let mut merger_destination = String::new();

            loop {
                tokio::select! {
                    line = lines.next_line() => {
                        match line {
                            Ok(Some(line)) => {
                                if let Some((percent, speed, eta)) = parse_progress_line(&line) {
                                    let _ = app_clone.emit(
                                        "download-progress",
                                        DownloadProgress {
                                            download_id: dl_id,
                                            percent,
                                            speed,
                                            eta,
                                        },
                                    );
                                }
                                if line.contains("[download] Destination:") {
                                    if let Some((_, path)) = line.split_once("Destination: ") {
                                        last_destination = path.trim().to_string();
                                    }
                                }
                                if line.contains("[Merger] Merging formats into") {
                                    if let Some(rest) = line.split_once("[Merger] Merging formats into \"") {
                                        if let Some(path) = rest.1.strip_suffix('"') {
                                            merger_destination = path.trim().to_string();
                                        }
                                    }
                                }
                            }
                            Ok(None) => break,
                            Err(_) => break,
                        }
                    }
                    line = stderr_lines.next_line() => {
                        if let Ok(Some(line)) = line {
                            if !line.trim().is_empty() {
                                stderr_buf.push_str(&line);
                                stderr_buf.push('\n');
                            }
                        }
                    }
                }
            }

            // Drain remaining stderr
            while let Ok(Some(line)) = stderr_lines.next_line().await {
                if !line.trim().is_empty() {
                    stderr_buf.push_str(&line);
                    stderr_buf.push('\n');
                }
            }

            // Remove from active downloads and get exit status
            let child = {
                let mut map = active_downloads().lock().unwrap();
                map.remove(&dl_id)
            };
            let status = if let Some(mut child) = child {
                child.wait().await
            } else {
                // Process was cancelled
                continue;
            };

            match status {
                Ok(exit_status) if exit_status.success() => {
                    let file_path = if !merger_destination.is_empty() {
                        merger_destination
                    } else if !last_destination.is_empty() {
                        last_destination
                    } else {
                        String::new()
                    };

                    let file_size = if !file_path.is_empty() {
                        std::fs::metadata(&file_path).ok().map(|m| m.len() as i64)
                    } else {
                        None
                    };

                    let conn = task_db.conn();
                    let _ = Download::set_status(&conn, dl_id, "completed");
                    let _ = Download::set_result(
                        &conn,
                        dl_id,
                        Some(&file_path),
                        file_size,
                        None,
                    );
                }
                Ok(_) => {
                    let err_msg = if !stderr_buf.trim().is_empty() {
                        categorize_ytdlp_error(&stderr_buf)
                    } else {
                        "yt-dlp завершился с ошибкой".to_string()
                    };
                    let conn = task_db.conn();
                    let _ = Download::set_status(&conn, dl_id, "failed");
                    let _ = Download::set_result(
                        &conn,
                        dl_id,
                        None,
                        None,
                        Some(&err_msg),
                    );
                    let _ = app_clone.emit(
                        "download-error",
                        DownloadError {
                            download_id: dl_id,
                            error: err_msg,
                        },
                    );
                }
                Err(e) => {
                    let err_msg = format!("Ошибка ожидания: {e}");
                    let conn = task_db.conn();
                    let _ = Download::set_status(&conn, dl_id, "failed");
                    let _ = Download::set_result(
                        &conn,
                        dl_id,
                        None,
                        None,
                        Some(&err_msg),
                    );
                    let _ = app_clone.emit(
                        "download-error",
                        DownloadError {
                            download_id: dl_id,
                            error: err_msg,
                        },
                    );
                }
            }
        }
    });

    Ok(DownloadResult {
        download_id: first_dl_id,
        video_id: first_video_id,
        status: "downloading".to_string(),
    })
}

#[tauri::command]
pub async fn get_download_status(
    download_id: i64,
    db: tauri::State<'_, Database>,
) -> Result<Download, String> {
    let conn = db.conn();
    Download::get_by_id(&conn, download_id)
        .map_err(|e| format!("Ошибка получения статуса: {e}"))?
        .ok_or_else(|| format!("Загрузка {download_id} не найдена"))
}

#[tauri::command]
pub async fn get_all_downloads(
    db: tauri::State<'_, Database>,
) -> Result<Vec<Download>, String> {
    let conn = db.conn();
    Download::list_all(&conn).map_err(|e| format!("Ошибка получения загрузок: {e}"))
}

#[tauri::command]
pub async fn get_all_playlists(
    db: tauri::State<'_, Database>,
) -> Result<Vec<Playlist>, String> {
    let conn = db.conn();
    Playlist::list_all(&conn).map_err(|e| format!("Ошибка получения плейлистов: {e}"))
}

#[tauri::command]
pub async fn delete_download(
    id: i64,
    db: tauri::State<'_, Database>,
) -> Result<bool, String> {
    let conn = db.conn();
    Download::delete(&conn, id).map_err(|e| format!("Ошибка удаления: {e}"))
}

#[tauri::command]
pub async fn delete_playlist(
    id: i64,
    db: tauri::State<'_, Database>,
) -> Result<bool, String> {
    let conn = db.conn();
    Playlist::delete(&conn, id).map_err(|e| format!("Ошибка удаления плейлиста: {e}"))
}

#[tauri::command]
pub async fn open_download_folder() -> Result<(), String> {
    let dir = output_dir();
    let _ = std::fs::create_dir_all(&dir);
    tokio::process::Command::new("open")
        .arg(dir.to_str().unwrap_or("."))
        .output()
        .await
        .map_err(|e| format!("Ошибка открытия папки: {e}"))?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Stub commands (frontend expects them, implementations TBD)
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn cancel_download(download_id: i64, db: tauri::State<'_, Database>) -> Result<(), String> {
    // Set status in DB first, then drop the connection before any await
    {
        let conn = db.conn();
        Download::set_status(&conn, download_id, "cancelled")
            .map_err(|e| format!("Ошибка отмены: {e}"))?;
    }

    // BUG 4 FIX: Kill the yt-dlp process if active
    let child = active_downloads().lock().unwrap().remove(&download_id);
    if let Some(mut child) = child {
        let _ = child.kill().await;
        let _ = child.wait().await;
    }

    Ok(())
}

#[tauri::command]
pub async fn get_download_folder() -> Result<String, String> {
    Ok(output_dir().to_string_lossy().to_string())
}

#[tauri::command]
pub async fn sync_playlist(
    playlist_id: i64,
    db: tauri::State<'_, Database>,
    app: AppHandle,
) -> Result<SyncResult, String> {
    let db_path = {
        let conn = db.conn();
        drop(conn);
        app.path()
            .app_data_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join("autozakachka.db")
    };

    sync_playlist_inner(playlist_id, &db_path, &app).await
}

/// Core sync logic — fetches playlist from yt-dlp, compares with DB, downloads only new videos.
async fn sync_playlist_inner(
    playlist_id: i64,
    db_path: &std::path::Path,
    app: &AppHandle,
) -> Result<SyncResult, String> {
    // 1. Get playlist from DB
    let playlist = {
        let db = Database::new(db_path)
            .map_err(|e| format!("Ошибка открытия БД: {e}"))?;
        let conn = db.conn();
        Playlist::get_by_id(&conn, playlist_id)
            .map_err(|e| format!("Ошибка получения плейлиста: {e}"))?
            .ok_or_else(|| format!("Плейлист {playlist_id} не найден"))?
    };

    // 2. Get existing video youtube_ids for this playlist
    let existing_ids: HashSet<String> = {
        let db = Database::new(db_path)
            .map_err(|e| format!("Ошибка открытия БД: {e}"))?;
        let conn = db.conn();
        Video::list_youtube_ids_by_playlist(&conn, playlist_id)
            .map_err(|e| format!("Ошибка получения видео: {e}"))?
            .into_iter()
            .collect()
    };

    // 3. Fetch playlist from yt-dlp
    let url = format!("https://www.youtube.com/playlist?list={}", playlist.youtube_id);

    let info_cookie_args = {
        let db = Database::new(db_path)
            .map_err(|e| format!("Ошибка открытия БД: {e}"))?;
        let conn = db.conn();
        cookie_args_for_info(&conn)
    };

    let mut info_args: Vec<String> = vec![
        "--flat-playlist".into(),
        "--dump-json".into(),
        "--no-download".into(),
    ];
    info_args.extend(info_cookie_args);
    info_args.push(url);

    let info_output = yt_dlp_command(app)?
        .args(&info_args)
        .output()
        .await
        .map_err(|e| format!("Не удалось запустить yt-dlp: {e}"))?;

    if !info_output.status.success() {
        let stderr = String::from_utf8_lossy(&info_output.stderr);
        return Err(format!("yt-dlp ошибка: {stderr}"));
    }

    // 4. Parse playlist entries
    let stdout = String::from_utf8_lossy(&info_output.stdout);
    let mut video_entries: Vec<serde_json::Value> = Vec::new();
    for line in stdout.lines() {
        if line.trim().is_empty() {
            continue;
        }
        if let Ok(entry) = serde_json::from_str::<serde_json::Value>(line) {
            video_entries.push(entry);
        }
    }

    let total_in_playlist = video_entries.len();
    let already_downloaded = existing_ids.len();

    // 5. Filter new videos (not in DB yet)
    let new_entries: Vec<&serde_json::Value> = video_entries
        .iter()
        .filter(|e| match e["id"].as_str() {
            Some(id) => !existing_ids.contains(id),
            None => false,
        })
        .collect();

    let new_videos_found = new_entries.len();

    // 6. If no new videos, just touch the playlist and return
    if new_videos_found == 0 {
        let db = Database::new(db_path)
            .map_err(|e| format!("Ошибка открытия БД: {e}"))?;
        let conn = db.conn();
        let _ = Playlist::touch(&conn, playlist_id);
        let _ = Playlist::update_video_count(&conn, playlist_id, total_in_playlist as i64);

        return Ok(SyncResult {
            new_videos_found: 0,
            total_in_playlist,
            already_downloaded,
            downloads_started: 0,
            message: format!("Новых видео не найдено. Всего в плейлисте: {total_in_playlist}"),
        });
    }

    // 7. Create video and download records for new videos only
    let mut download_ids: Vec<i64> = Vec::new();
    {
        let db = Database::new(db_path)
            .map_err(|e| format!("Ошибка открытия БД: {e}"))?;
        let conn = db.conn();

        // Read default format/quality from settings
        let dl_format = Setting::get(&conn, "default_format")
            .ok()
            .flatten()
            .unwrap_or_else(|| "mp4".to_string());
        let dl_quality = Setting::get(&conn, "default_quality")
            .ok()
            .flatten()
            .unwrap_or_else(|| "best".to_string());

        for entry in &new_entries {
            let yt_id = entry["id"].as_str().unwrap_or("unknown");
            let title = entry["title"].as_str().unwrap_or("Неизвестное видео");
            let channel = entry["uploader"].as_str().map(|s| s.to_string());
            let duration = entry["duration"].as_i64();
            let page_url = format!("https://www.youtube.com/watch?v={yt_id}");

            let new_video = NewVideo {
                youtube_id: yt_id.to_string(),
                playlist_id: Some(playlist_id),
                title: title.to_string(),
                channel_name: channel,
                duration_seconds: duration,
                thumbnail_url: None,
                page_url,
            };

            match Video::insert(&conn, &new_video) {
                Ok(vid_id) => {
                    let new_dl = NewDownload {
                        video_id: vid_id,
                        quality: dl_quality.clone(),
                        format: dl_format.clone(),
                    };
                    if let Ok(dl_id) = Download::insert(&conn, &new_dl) {
                        download_ids.push(dl_id);
                    }
                }
                Err(e) => {
                    log::warn!("Синхронизация: ошибка сохранения видео {yt_id}: {e}");
                }
            }
        }
    }

    // 8. Update playlist timestamp and video count
    {
        let db = Database::new(db_path)
            .map_err(|e| format!("Ошибка открытия БД: {e}"))?;
        let conn = db.conn();
        let _ = Playlist::touch(&conn, playlist_id);
        let _ = Playlist::update_video_count(&conn, playlist_id, total_in_playlist as i64);
    }

    let downloads_started = download_ids.len();

    // 9. Spawn sequential downloads for new videos
    if !download_ids.is_empty() {
        let task_db_path = db_path.to_path_buf();
        let app_clone = app.clone();
        let pl_id = playlist_id;
        let pl_title = playlist.title.clone();
        let sync_new = new_videos_found;
        let sync_total = total_in_playlist;
        let sync_existing = already_downloaded;

        tokio::spawn(async move {
            let task_db = match Database::new(&task_db_path) {
                Ok(db) => db,
                Err(e) => {
                    log::error!("Синхронизация: не удалось открыть БД: {e}");
                    return;
                }
            };

            for (i, &dl_id) in download_ids.iter().enumerate() {
                // Get video URL and title from DB
                let (video_url, vid_title) = {
                    let conn = task_db.conn();
                    if let Ok(Some(dl)) = Download::get_by_id(&conn, dl_id) {
                        if let Ok(Some(vid)) = Video::get_by_id(&conn, dl.video_id) {
                            (vid.page_url, vid.title)
                        } else {
                            let err_msg = format!("Видео не найдено для загрузки {dl_id}");
                            let _ = Download::set_status(&conn, dl_id, "failed");
                            let _ = Download::set_result(&conn, dl_id, None, None, Some(&err_msg));
                            continue;
                        }
                    } else {
                        let err_msg = format!("Загрузка {dl_id} не найдена");
                        let _ = Download::set_status(&conn, dl_id, "failed");
                        let _ = Download::set_result(&conn, dl_id, None, None, Some(&err_msg));
                        continue;
                    }
                };

                // Get format/quality from download record
                let (dl_format, dl_quality) = {
                    let conn = task_db.conn();
                    match Download::get_by_id(&conn, dl_id) {
                        Ok(Some(dl)) => (dl.format, dl.quality),
                        _ => ("mp4".to_string(), "best".to_string()),
                    }
                };

                log::info!(
                    "Синхронизация: загрузка {}/{}: {} (плейлист: {})",
                    i + 1,
                    download_ids.len(),
                    vid_title,
                    pl_title
                );

                let dir = output_dir();
                let _ = std::fs::create_dir_all(&dir);
                let output_template = dir.join("%(title)s.%(ext)s").to_string_lossy().to_string();

                let mut args = format_args(&dl_format, &dl_quality, None);
                let dl_cookie_args = {
                    let conn = task_db.conn();
                    cookie_args_from_settings(&conn)
                };
                args.extend(dl_cookie_args);
                args.push("--newline".into());
                args.push("--progress".into());
                args.push("-o".into());
                args.push(output_template);
                args.push(video_url);

                // Update status
                {
                    let conn = task_db.conn();
                    let _ = Download::set_status(&conn, dl_id, "downloading");
                }

                let ytdlp_path = match yt_dlp_binary_path(&app_clone) {
                    Ok(p) => p,
                    Err(e) => {
                        let conn = task_db.conn();
                        let _ = Download::set_status(&conn, dl_id, "failed");
                        let _ = Download::set_result(&conn, dl_id, None, None, Some(&e));
                        let _ = app_clone.emit(
                            "download-error",
                            DownloadError {
                                download_id: dl_id,
                                error: e,
                            },
                        );
                        continue;
                    }
                };
                let mut child = match tokio::process::Command::new(ytdlp_path)
                    .args(&args)
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .spawn()
                {
                    Ok(child) => child,
                    Err(e) => {
                        let err_msg = format!("Ошибка запуска: {e}");
                        let conn = task_db.conn();
                        let _ = Download::set_status(&conn, dl_id, "failed");
                        let _ = Download::set_result(&conn, dl_id, None, None, Some(&err_msg));
                        let _ = app_clone.emit(
                            "download-error",
                            DownloadError {
                                download_id: dl_id,
                                error: err_msg,
                            },
                        );
                        continue;
                    }
                };

                let stdout = child.stdout.take().expect("stdout was piped");
                let stderr = child.stderr.take().expect("stderr was piped");
                active_downloads().lock().unwrap().insert(dl_id, child);

                let reader = tokio::io::BufReader::new(stdout);
                let mut lines = reader.lines();
                let stderr_reader = tokio::io::BufReader::new(stderr);
                let mut stderr_lines = stderr_reader.lines();
                let mut stderr_buf = String::new();
                let mut last_destination = String::new();
                let mut merger_destination = String::new();

                loop {
                    tokio::select! {
                        line = lines.next_line() => {
                            match line {
                                Ok(Some(line)) => {
                                    if let Some((percent, speed, eta)) = parse_progress_line(&line) {
                                        let _ = app_clone.emit(
                                            "download-progress",
                                            DownloadProgress {
                                                download_id: dl_id,
                                                percent,
                                                speed,
                                                eta,
                                            },
                                        );
                                    }
                                    if line.contains("[download] Destination:") {
                                        if let Some((_, path)) = line.split_once("Destination: ") {
                                            last_destination = path.trim().to_string();
                                        }
                                    }
                                    if line.contains("[Merger] Merging formats into") {
                                        if let Some(rest) = line.split_once("[Merger] Merging formats into \"") {
                                            if let Some(path) = rest.1.strip_suffix('"') {
                                                merger_destination = path.trim().to_string();
                                            }
                                        }
                                    }
                                }
                                Ok(None) => break,
                                Err(_) => break,
                            }
                        }
                        line = stderr_lines.next_line() => {
                            if let Ok(Some(line)) = line {
                                if !line.trim().is_empty() {
                                    stderr_buf.push_str(&line);
                                    stderr_buf.push('\n');
                                }
                            }
                        }
                    }
                }

                while let Ok(Some(line)) = stderr_lines.next_line().await {
                    if !line.trim().is_empty() {
                        stderr_buf.push_str(&line);
                        stderr_buf.push('\n');
                    }
                }

                let child = {
                    let mut map = active_downloads().lock().unwrap();
                    map.remove(&dl_id)
                };
                let status = if let Some(mut child) = child {
                    child.wait().await
                } else {
                    // Process was cancelled
                    continue;
                };

                match status {
                    Ok(exit_status) if exit_status.success() => {
                        let file_path = if !merger_destination.is_empty() {
                            merger_destination
                        } else if !last_destination.is_empty() {
                            last_destination
                        } else {
                            String::new()
                        };
                        let file_size = if !file_path.is_empty() {
                            std::fs::metadata(&file_path).ok().map(|m| m.len() as i64)
                        } else {
                            None
                        };
                        let conn = task_db.conn();
                        let _ = Download::set_status(&conn, dl_id, "completed");
                        let _ = Download::set_result(
                            &conn,
                            dl_id,
                            Some(&file_path),
                            file_size,
                            None,
                        );
                    }
                    Ok(_) => {
                        let err_msg = if !stderr_buf.trim().is_empty() {
                            categorize_ytdlp_error(&stderr_buf)
                        } else {
                            "yt-dlp завершился с ошибкой".to_string()
                        };
                        let conn = task_db.conn();
                        let _ = Download::set_status(&conn, dl_id, "failed");
                        let _ = Download::set_result(&conn, dl_id, None, None, Some(&err_msg));
                        let _ = app_clone.emit(
                            "download-error",
                            DownloadError {
                                download_id: dl_id,
                                error: err_msg,
                            },
                        );
                    }
                    Err(e) => {
                        let err_msg = format!("Ошибка ожидания: {e}");
                        let conn = task_db.conn();
                        let _ = Download::set_status(&conn, dl_id, "failed");
                        let _ = Download::set_result(&conn, dl_id, None, None, Some(&err_msg));
                        let _ = app_clone.emit(
                            "download-error",
                            DownloadError {
                                download_id: dl_id,
                                error: err_msg,
                            },
                        );
                    }
                }
            }

            // Emit sync-complete event with results
            let _ = app_clone.emit(
                "sync-complete",
                SyncComplete {
                    playlist_id: pl_id,
                    result: SyncResult {
                        new_videos_found: sync_new,
                        total_in_playlist: sync_total,
                        already_downloaded: sync_existing,
                        downloads_started: download_ids.len(),
                        message: format!(
                            "Синхронизация завершена. Новых: {}, загружено: {}",
                            sync_new,
                            download_ids.len()
                        ),
                    },
                },
            );
        });
    }

    Ok(SyncResult {
        new_videos_found,
        total_in_playlist,
        already_downloaded,
        downloads_started,
        message: if downloads_started > 0 {
            format!("Найдено новых видео: {new_videos_found}. Загрузка начата.")
        } else {
            format!("Новых видео не найдено. Всего: {total_in_playlist}")
        },
    })
}

#[tauri::command]
pub async fn get_default_format(db: tauri::State<'_, Database>) -> Result<String, String> {
    let conn = db.conn();
    Ok(crate::db::models::Setting::get(&conn, "default_format")
        .unwrap_or(None)
        .unwrap_or_else(|| "mp4".to_string()))
}

#[tauri::command]
pub async fn set_default_format(format: String, db: tauri::State<'_, Database>) -> Result<(), String> {
    let conn = db.conn();
    crate::db::models::Setting::set(&conn, "default_format", &format)
        .map_err(|e| format!("Ошибка сохранения настройки: {e}"))
}

#[tauri::command]
pub async fn get_auto_sync(db: tauri::State<'_, Database>) -> Result<bool, String> {
    let conn = db.conn();
    Ok(crate::db::models::Setting::get_bool(&conn, "auto_sync")
        .unwrap_or(None)
        .unwrap_or(false))
}

#[tauri::command]
pub async fn set_auto_sync(enabled: bool, db: tauri::State<'_, Database>) -> Result<(), String> {
    let conn = db.conn();
    let val = if enabled { "true" } else { "false" };
    crate::db::models::Setting::set(&conn, "auto_sync", val)
        .map_err(|e| format!("Ошибка сохранения настройки: {e}"))
}

// ---------------------------------------------------------------------------
// Per-playlist auto-sync toggle and interval
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn toggle_auto_sync(
    playlist_id: i64,
    enabled: bool,
    db: tauri::State<'_, Database>,
) -> Result<(), String> {
    let conn = db.conn();
    let key = format!("auto_sync_playlist_{playlist_id}");
    let val = if enabled { "true" } else { "false" };
    Setting::set(&conn, &key, val)
        .map_err(|e| format!("Ошибка сохранения настройки: {e}"))
}

#[tauri::command]
pub async fn get_auto_sync_interval(db: tauri::State<'_, Database>) -> Result<u64, String> {
    let conn = db.conn();
    Ok(Setting::get(&conn, "auto_sync_interval_minutes")
        .ok()
        .flatten()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(60))
}

#[tauri::command]
pub async fn set_auto_sync_interval(
    minutes: u64,
    db: tauri::State<'_, Database>,
) -> Result<(), String> {
    if minutes < 1 {
        return Err("Интервал должен быть не менее 1 минуты".to_string());
    }
    let conn = db.conn();
    Setting::set(&conn, "auto_sync_interval_minutes", &minutes.to_string())
        .map_err(|e| format!("Ошибка сохранения настройки: {e}"))
}

// ---------------------------------------------------------------------------
// Auto-sync background loop
// ---------------------------------------------------------------------------

/// Start the background auto-sync loop. Checks playlists with auto-sync enabled
/// every N minutes (from settings, default 60) and syncs new videos.
/// Must be called from within a Tokio runtime.
pub async fn start_auto_sync_loop(app: AppHandle) {
    // Small delay before starting the loop
    tokio::time::sleep(std::time::Duration::from_secs(30)).await;

    loop {
        let db_path = app
            .path()
            .app_data_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join("autozakachka.db");

        // Read sync interval from settings
        let interval_minutes = {
            match Database::new(&db_path) {
                Ok(db) => {
                    let conn = db.conn();
                    Setting::get(&conn, "auto_sync_interval_minutes")
                        .ok()
                        .flatten()
                        .and_then(|v| v.parse::<u64>().ok())
                        .unwrap_or(60)
                }
                Err(_) => 60,
            }
        };

        tokio::time::sleep(std::time::Duration::from_secs(interval_minutes * 60)).await;

        // Check global auto_sync setting
        let global_enabled = {
            match Database::new(&db_path) {
                Ok(db) => {
                    let conn = db.conn();
                    Setting::get_bool(&conn, "auto_sync")
                        .ok()
                        .flatten()
                        .unwrap_or(false)
                }
                Err(_) => false,
            }
        };

        if !global_enabled {
            continue;
        }

        // Get all playlists and check per-playlist auto-sync
        let db = match Database::new(&db_path) {
            Ok(db) => db,
            Err(e) => {
                log::error!("Автосинхронизация: не удалось открыть БД: {e}");
                continue;
            }
        };

        let playlists = {
            let conn = db.conn();
            match Playlist::list_all(&conn) {
                Ok(pls) => pls,
                Err(e) => {
                    log::error!("Автосинхронизация: не удалось получить плейлисты: {e}");
                    continue;
                }
            }
        };

        for pl in &playlists {
            let key = format!("auto_sync_playlist_{}", pl.id);
            let enabled = {
                let conn = db.conn();
                Setting::get_bool(&conn, &key)
                    .ok()
                    .flatten()
                    .unwrap_or(false)
            };

            if !enabled {
                continue;
            }

            log::info!(
                "Автосинхронизация: синхронизация '{}' ({})",
                pl.title,
                pl.youtube_id
            );

            if let Err(e) = sync_playlist_inner(pl.id, &db_path, &app).await {
                log::error!(
                    "Автосинхронизация: ошибка синхронизации '{}': {}",
                    pl.title,
                    e
                );
            }
        }
    }
}

#[tauri::command]
pub async fn get_mcp_server_status() -> Result<bool, String> {
    // Check if MCP server port is listening
    for port in 8800..8810 {
        if tokio::net::TcpStream::connect(format!("127.0.0.1:{port}")).await.is_ok() {
            return Ok(true);
        }
    }
    Ok(false)
}

#[tauri::command]
pub async fn fetch_video_info(url: String, app: AppHandle) -> Result<VideoInfo, String> {
    let url = url.trim().to_string();
    if url.is_empty() {
        return Err("URL не может быть пустым".to_string());
    }

    let info_output = yt_dlp_command(&app)?
        .args([
            "--remote-components", "ejs:github",
            "--dump-json", "--no-download", &url,
        ])
        .output()
        .await
        .map_err(|e| format!("Не удалось запустить yt-dlp: {e}"))?;

    if !info_output.status.success() {
        let stderr = String::from_utf8_lossy(&info_output.stderr);
        return Err(format!("yt-dlp ошибка: {stderr}"));
    }

    let info: serde_json::Value = serde_json::from_slice(&info_output.stdout)
        .map_err(|e| format!("Ошибка парсинга информации о видео: {e}"))?;

    Ok(VideoInfo {
        title: info["title"].as_str().unwrap_or("Неизвестное видео").to_string(),
        channel: info["uploader"].as_str().map(|s| s.to_string()),
        duration_seconds: info["duration"].as_i64(),
        thumbnail_url: info["thumbnail"].as_str().map(|s| s.to_string()),
    })
}

#[tauri::command]
pub async fn retry_download(
    download_id: i64,
    db: tauri::State<'_, Database>,
    app: AppHandle,
) -> Result<Download, String> {
    // Read the existing download record
    let (video_url, quality, format) = {
        let conn = db.conn();
        let dl = Download::get_by_id(&conn, download_id)
            .map_err(|e| format!("Ошибка получения загрузки: {e}"))?
            .ok_or_else(|| format!("Загрузка {download_id} не найдена"))?;

        if dl.status != "failed" {
            return Err("Повтор доступен только для загрузок со статусом «ошибка»".to_string());
        }

        let vid = crate::db::models::Video::get_by_id(&conn, dl.video_id)
            .map_err(|e| format!("Ошибка получения видео: {e}"))?
            .ok_or_else(|| format!("Видео {} не найдено", dl.video_id))?;

        (vid.page_url, dl.quality, dl.format)
    };

    // Reset status to downloading
    {
        let conn = db.conn();
        Download::set_status(&conn, download_id, "downloading")
            .map_err(|e| format!("Ошибка обновления статуса: {e}"))?;
        Download::set_result(&conn, download_id, None, None, None)
            .map_err(|e| format!("Ошибка сброса результата: {e}"))?;
    }

    // Build output path
    let dir = output_dir();
    let _ = std::fs::create_dir_all(&dir);
    let output_template = dir.join("%(title)s.%(ext)s").to_string_lossy().to_string();

    let mut args = format_args(&format, &quality, Some("192"));
    // Inject cookies from browser if enabled
    {
        let conn = db.conn();
        let dl_cookie_args = cookie_args_from_settings(&conn);
        args.extend(dl_cookie_args);
    }
    args.push("--newline".into());
    args.push("--progress".into());
    args.push("-o".into());
    args.push(output_template);
    args.push(video_url.clone());

    let db_path = {
        let conn = db.conn();
        drop(conn);
        app.path()
            .app_data_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join("autozakachka.db")
    };

    let app_clone = app.clone();
    tokio::spawn(async move {
        let task_db = match Database::new(&db_path) {
            Ok(db) => db,
            Err(e) => {
                let err_msg = format!("Failed to open DB in retry task: {e}");
                log::error!("{err_msg}");
                let _ = app_clone.emit(
                    "download-error",
                    DownloadError {
                        download_id,
                        error: err_msg,
                    },
                );
                return;
            }
        };

        let ytdlp_path = match yt_dlp_binary_path(&app_clone) {
            Ok(p) => p,
            Err(e) => {
                let conn = task_db.conn();
                let _ = Download::set_status(&conn, download_id, "failed");
                let _ = Download::set_result(&conn, download_id, None, None, Some(&e));
                let _ = app_clone.emit(
                    "download-error",
                    DownloadError {
                        download_id,
                        error: e,
                    },
                );
                return;
            }
        };
        let mut child = match tokio::process::Command::new(ytdlp_path)
            .args(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        {
            Ok(child) => child,
            Err(e) => {
                let err_msg = format!("Ошибка запуска yt-dlp: {e}");
                let conn = task_db.conn();
                let _ = Download::set_status(&conn, download_id, "failed");
                let _ = Download::set_result(&conn, download_id, None, None, Some(&err_msg));
                let _ = app_clone.emit(
                    "download-error",
                    DownloadError {
                        download_id,
                        error: err_msg,
                    },
                );
                return;
            }
        };

        let stdout = child.stdout.take().expect("stdout was piped");
        let stderr = child.stderr.take().expect("stderr was piped");
        active_downloads().lock().unwrap().insert(download_id, child);

        let reader = tokio::io::BufReader::new(stdout);
        let mut lines = reader.lines();

        let stderr_reader = tokio::io::BufReader::new(stderr);
        let mut stderr_lines = stderr_reader.lines();
        let mut stderr_buf = String::new();

        let mut last_destination = String::new();
        let mut merger_destination = String::new();

        loop {
            tokio::select! {
                line = lines.next_line() => {
                    match line {
                        Ok(Some(line)) => {
                            if let Some((percent, speed, eta)) = parse_progress_line(&line) {
                                let _ = app_clone.emit(
                                    "download-progress",
                                    DownloadProgress {
                                        download_id,
                                        percent,
                                        speed,
                                        eta,
                                    },
                                );
                            }
                            if line.contains("[download] Destination:") {
                                if let Some((_, path)) = line.split_once("Destination: ") {
                                    last_destination = path.trim().to_string();
                                }
                            }
                            if line.contains("[Merger] Merging formats into") {
                                if let Some(rest) = line.split_once("[Merger] Merging formats into \"") {
                                    if let Some(path) = rest.1.strip_suffix('"') {
                                        merger_destination = path.trim().to_string();
                                    }
                                }
                            }
                        }
                        Ok(None) => break,
                        Err(_) => break,
                    }
                }
                line = stderr_lines.next_line() => {
                    if let Ok(Some(line)) = line {
                        if !line.trim().is_empty() {
                            stderr_buf.push_str(&line);
                            stderr_buf.push('\n');
                        }
                    }
                }
            }
        }

        while let Ok(Some(line)) = stderr_lines.next_line().await {
            if !line.trim().is_empty() {
                stderr_buf.push_str(&line);
                stderr_buf.push('\n');
            }
        }

        let child = {
            let mut map = active_downloads().lock().unwrap();
            map.remove(&download_id)
        };
        let status = if let Some(mut child) = child {
            child.wait().await
        } else {
            return;
        };

        match status {
            Ok(exit_status) if exit_status.success() => {
                let file_path = if !merger_destination.is_empty() {
                    merger_destination
                } else if !last_destination.is_empty() {
                    last_destination
                } else {
                    String::new()
                };

                let file_size = if !file_path.is_empty() {
                    std::fs::metadata(&file_path).ok().map(|m| m.len() as i64)
                } else {
                    None
                };

                let conn = task_db.conn();
                let _ = Download::set_status(&conn, download_id, "completed");
                let _ = Download::set_result(
                    &conn,
                    download_id,
                    Some(&file_path),
                    file_size,
                    None,
                );

                let _ = app_clone.emit(
                    "download-complete",
                    DownloadComplete {
                        download_id,
                        file_path,
                        file_size,
                    },
                );
            }
            Ok(_) => {
                let err_msg = if !stderr_buf.trim().is_empty() {
                    categorize_ytdlp_error(&stderr_buf)
                } else {
                    "yt-dlp завершился с ошибкой".to_string()
                };
                let conn = task_db.conn();
                let _ = Download::set_status(&conn, download_id, "failed");
                let _ = Download::set_result(&conn, download_id, None, None, Some(&err_msg));
                let _ = app_clone.emit(
                    "download-error",
                    DownloadError {
                        download_id,
                        error: err_msg,
                    },
                );
            }
            Err(e) => {
                let err_msg = format!("Ошибка ожидания yt-dlp: {e}");
                let conn = task_db.conn();
                let _ = Download::set_status(&conn, download_id, "failed");
                let _ = Download::set_result(&conn, download_id, None, None, Some(&err_msg));
                let _ = app_clone.emit(
                    "download-error",
                    DownloadError {
                        download_id,
                        error: err_msg,
                    },
                );
            }
        }
    });

    // Return updated record
    let conn = db.conn();
    Download::get_by_id(&conn, download_id)
        .map_err(|e| format!("Ошибка получения загрузки: {e}"))?
        .ok_or_else(|| "Загрузка не найдена после обновления".to_string())
}

#[tauri::command]
pub async fn get_default_mp3_bitrate(db: tauri::State<'_, Database>) -> Result<String, String> {
    let conn = db.conn();
    Ok(Setting::get(&conn, "default_mp3_bitrate")
        .unwrap_or(None)
        .unwrap_or_else(|| "192".to_string()))
}

#[tauri::command]
pub async fn set_default_mp3_bitrate(bitrate: String, db: tauri::State<'_, Database>) -> Result<(), String> {
    let conn = db.conn();
    Setting::set(&conn, "default_mp3_bitrate", &bitrate)
        .map_err(|e| format!("Ошибка сохранения настройки: {e}"))
}

#[tauri::command]
pub async fn get_default_subtitles(db: tauri::State<'_, Database>) -> Result<bool, String> {
    let conn = db.conn();
    Ok(crate::db::models::Setting::get_bool(&conn, "default_subtitles")
        .unwrap_or(None)
        .unwrap_or(false))
}

#[tauri::command]
pub async fn set_default_subtitles(enabled: bool, db: tauri::State<'_, Database>) -> Result<(), String> {
    let conn = db.conn();
    let val = if enabled { "true" } else { "false" };
    crate::db::models::Setting::set(&conn, "default_subtitles", val)
        .map_err(|e| format!("Ошибка сохранения настройки: {e}"))
}

// ---------------------------------------------------------------------------
// Cookie commands
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn get_cookies_enabled(db: tauri::State<'_, Database>) -> Result<bool, String> {
    let conn = db.conn();
    Ok(Setting::get_bool(&conn, "cookies_enabled")
        .unwrap_or(None)
        .unwrap_or(false))
}

#[tauri::command]
pub async fn set_cookies_enabled(enabled: bool, db: tauri::State<'_, Database>) -> Result<(), String> {
    let conn = db.conn();
    let val = if enabled { "true" } else { "false" };
    Setting::set(&conn, "cookies_enabled", val)
        .map_err(|e| format!("Ошибка сохранения настройки: {e}"))
}

#[tauri::command]
pub async fn get_cookie_browser(db: tauri::State<'_, Database>) -> Result<String, String> {
    let conn = db.conn();
    Ok(Setting::get(&conn, "cookie_browser")
        .unwrap_or(None)
        .unwrap_or_else(|| "chrome".to_string()))
}

#[tauri::command]
pub async fn set_cookie_browser(browser: String, db: tauri::State<'_, Database>) -> Result<(), String> {
    let valid = matches!(browser.as_str(), "chrome" | "firefox" | "safari" | "brave" | "edge" | "opera" | "none");
    if !valid {
        return Err(format!("Неподдерживаемый браузер: {browser}. Поддерживаются: chrome, firefox, safari, brave, edge, opera, none"));
    }
    let conn = db.conn();
    Setting::set(&conn, "cookie_browser", &browser)
        .map_err(|e| format!("Ошибка сохранения настройки: {e}"))
}

#[tauri::command]
pub async fn get_cookies_file_path(db: tauri::State<'_, Database>) -> Result<Option<String>, String> {
    let conn = db.conn();
    Setting::get(&conn, "cookies_file_path")
        .map_err(|e| format!("Ошибка чтения настройки: {e}"))
}

#[tauri::command]
pub async fn set_cookies_file_path(path: String, db: tauri::State<'_, Database>) -> Result<(), String> {
    let conn = db.conn();
    Setting::set(&conn, "cookies_file_path", &path)
        .map_err(|e| format!("Ошибка сохранения настройки: {e}"))
}

#[tauri::command]
pub async fn load_cookies(browser: String, app: AppHandle) -> Result<String, String> {
    let valid = matches!(browser.as_str(), "chrome" | "firefox" | "safari" | "brave" | "edge" | "opera");
    if !valid {
        return Err(format!("Неподдерживаемый браузер: {browser}. Поддерживаются: chrome, firefox, safari, brave, edge, opera"));
    }
    // Run yt-dlp --cookies-from-browser <browser> --cookies <temp>/cookies.txt to export cookies
    let temp_dir = std::env::temp_dir();
    let cookies_path = temp_dir.join("autozakachka_cookies.txt");
    let cookies_str = cookies_path.to_string_lossy().to_string();

    let output = yt_dlp_command(&app)?
        .args([
            "--cookies-from-browser",
            &browser,
            "--cookies",
            &cookies_str,
            "--skip-download",
            "https://www.youtube.com",
        ])
        .output()
        .await
        .map_err(|e| format!("Не удалось запустить yt-dlp: {e}"))?;

    if output.status.success() {
        Ok("Cookies успешно загружены из браузера".to_string())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(format!("Ошибка загрузки cookies: {stderr}"))
    }
}

// ---------------------------------------------------------------------------
// yt-dlp version check & update
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YtDlpUpdateProgress {
    pub percent: f64,
    pub downloaded_mb: f64,
    pub speed_mb_s: f64,
    pub eta_seconds: u64,
    pub status: String,
}

#[tauri::command]
pub async fn check_yt_dlp_version(app: AppHandle) -> Result<String, String> {
    let output = yt_dlp_command(&app)?
        .arg("--version")
        .output()
        .await
        .map_err(|e| format!("Не удалось запустить yt-dlp: {e}"))?;

    if output.status.success() {
        let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
        Ok(version)
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(format!("Ошибка получения версии yt-dlp: {stderr}"))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YtDlpUpdateCheck {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
}

/// Check if a newer version of yt-dlp is available via GitHub releases.
#[tauri::command]
pub async fn check_yt_dlp_update_available(app: AppHandle) -> Result<YtDlpUpdateCheck, String> {
    // Get current installed version
    let current_output = yt_dlp_command(&app)?
        .arg("--version")
        .output()
        .await
        .map_err(|e| format!("Не удалось запустить yt-dlp: {e}"))?;

    if !current_output.status.success() {
        return Err("Не удалось получить текущую версию yt-dlp".into());
    }

    let current_version = String::from_utf8_lossy(&current_output.stdout).trim().to_string();

    // Get latest version tag from GitHub releases API
    let client = reqwest::Client::new();
    let resp = client
        .get("https://api.github.com/repos/yt-dlp/yt-dlp/releases/latest")
        .header("Accept", "application/vnd.github+json")
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
        .map_err(|e| format!("Не удалось проверить GitHub: {e}"))?;

    let json: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("Ошибка парсинга ответа GitHub: {e}"))?;

    // GitHub tag_name is like "2025.06.09" or "2025.06.09.1"
    let latest_version = json["tag_name"]
        .as_str()
        .unwrap_or("unknown")
        .to_string();

    let update_available = current_version != latest_version;

    Ok(YtDlpUpdateCheck {
        current_version,
        latest_version,
        update_available,
    })
}

#[tauri::command]
pub async fn update_yt_dlp(app: AppHandle) -> Result<String, String> {
    // First, get the current version
    let current_version = {
        let output = yt_dlp_command(&app)?
            .arg("--version")
            .output()
            .await
            .map_err(|e| format!("Не удалось получить текущую версию: {e}"))?;
        String::from_utf8_lossy(&output.stdout).trim().to_string()
    };

    log::info!("Текущая версия yt-dlp: {current_version}");

    // Emit initial status
    let _ = app.emit("yt-dlp-update-progress", YtDlpUpdateProgress {
        percent: 0.0,
        downloaded_mb: 0.0,
        speed_mb_s: 0.0,
        eta_seconds: 0,
        status: format!("Загрузка обновления с {current_version}..."),
    });

    // Download the new binary from GitHub Releases
    let download_url = yt_dlp_download_url();
    let bin_filename = yt_dlp_bin_filename();

    let resource_dir = app.path().resource_dir()
        .map_err(|e| format!("Не удалось найти папку ресурсов: {e}"))?;
    let bin_dir = resource_dir.join("bin");
    let bin_path = bin_dir.join(bin_filename);

    // Create a temp file first, then rename (atomic swap)
    let temp_path = bin_dir.join(format!("{bin_filename}.updating"));

    let client = reqwest::Client::new();
    let resp = client.get(download_url)
        .timeout(std::time::Duration::from_secs(120))
        .send()
        .await
        .map_err(|e| format!("Не удалось подключиться к GitHub: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("GitHub вернул ошибку: {}", resp.status()));
    }

    let total_size = resp.content_length().unwrap_or(0) as f64;

    let mut stream = resp.bytes_stream();
    let mut downloaded: u64 = 0;
    let mut file = tokio::fs::File::create(&temp_path).await
        .map_err(|e| format!("Не удалось создать файл: {e}"))?;

    let start_time = std::time::Instant::now();

    use tokio::io::AsyncWriteExt;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| format!("Ошибка чтения потока: {e}"))?;
        file.write_all(&chunk).await
            .map_err(|e| format!("Ошибка записи: {e}"))?;
        downloaded += chunk.len() as u64;

        let percent = if total_size > 0.0 { (downloaded as f64 / total_size) * 100.0 } else { 0.0 };
        let downloaded_mb = downloaded as f64 / (1024.0 * 1024.0);
        let total_mb = total_size / (1024.0 * 1024.0);
        let elapsed = start_time.elapsed().as_secs_f64();
        let speed_mb_s = if elapsed > 0.0 { downloaded_mb / elapsed } else { 0.0 };
        let eta_seconds = if speed_mb_s > 0.0 && total_size > 0.0 {
            ((total_size - downloaded as f64) / (speed_mb_s * 1024.0 * 1024.0)) as u64
        } else {
            0
        };

        let _ = app.emit("yt-dlp-update-progress", YtDlpUpdateProgress {
            percent,
            downloaded_mb,
            speed_mb_s,
            eta_seconds,
            status: format!("Загрузка: {:.1} МБ / {:.1} МБ", downloaded_mb, total_mb),
        });
    }

    file.flush().await.map_err(|e| format!("Ошибка сброса файла: {e}"))?;
    drop(file);

    // Make executable on Unix
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        tokio::fs::set_permissions(&temp_path, std::fs::Permissions::from_mode(0o755))
            .await
            .map_err(|e| format!("Не удалось установить права: {e}"))?;
    }

    // Atomic rename: replace old binary with new one
    tokio::fs::rename(&temp_path, &bin_path).await
        .map_err(|e| format!("Не удалось заменить бинарник: {e}"))?;

    // Get the new version
    let new_output = yt_dlp_command(&app)?
        .arg("--version")
        .output()
        .await
        .map_err(|e| format!("Не удалось получить новую версию: {e}"))?;

    let new_version = String::from_utf8_lossy(&new_output.stdout).trim().to_string();

    let _ = app.emit("yt-dlp-update-progress", YtDlpUpdateProgress {
        percent: 100.0,
        downloaded_mb: downloaded as f64 / (1024.0 * 1024.0),
        speed_mb_s: 0.0,
        eta_seconds: 0,
        status: format!("Обновлено: {current_version} → {new_version}"),
    });

    log::info!("yt-dlp обновлён: {current_version} → {new_version}");
    Ok(new_version)
}

// ---------------------------------------------------------------------------
// Resume interrupted downloads
// ---------------------------------------------------------------------------

/// Returns the count of downloads that were resumed.
#[tauri::command]
pub async fn resume_pending_downloads(
    db: tauri::State<'_, Database>,
    app: AppHandle,
) -> Result<i64, String> {
    // Find downloads that were interrupted (status = pending or downloading from a previous session)
    let pending_downloads = {
        let conn = db.conn();
        Download::list_active(&conn).map_err(|e| format!("Ошибка получения загрузок: {e}"))?
    };

    if pending_downloads.is_empty() {
        return Ok(0);
    }

    let count = pending_downloads.len() as i64;

    let db_path = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("autozakachka.db");

    let app_clone = app.clone();
    let download_ids: Vec<(i64, String, String, String)> = pending_downloads
        .iter()
        .filter_map(|dl| {
            let vid = {
                let conn = db.conn();
                crate::db::models::Video::get_by_id(&conn, dl.video_id).ok().flatten()?
            };
            Some((dl.id, vid.page_url, dl.quality.clone(), dl.format.clone()))
        })
        .collect();

    tokio::spawn(async move {
        let task_db = match Database::new(&db_path) {
            Ok(db) => db,
            Err(e) => {
                log::error!("Failed to open DB in resume task: {e}");
                return;
            }
        };

        for (dl_id, video_url, quality, format) in download_ids {
            // Re-check status in case it was cancelled while we were starting
            {
                let conn = task_db.conn();
                let current_status = Download::get_by_id(&conn, dl_id)
                    .ok()
                    .flatten()
                    .map(|d| d.status);
                match current_status.as_deref() {
                    Some("pending") | Some("downloading") => {}
                    _ => continue, // Was cancelled or completed in the meantime
                }
            }

            log::info!("Resuming download {dl_id}: {video_url}");

            let dir = output_dir();
            let _ = std::fs::create_dir_all(&dir);
            let output_template = dir.join("%(title)s.%(ext)s").to_string_lossy().to_string();

            let mut args = format_args(&format, &quality, None);
            // Inject cookies from browser if enabled
            {
                let conn = task_db.conn();
                let dl_cookie_args = cookie_args_from_settings(&conn);
                args.extend(dl_cookie_args);
            }
            args.push("--newline".into());
            args.push("--progress".into());
            args.push("-o".into());
            args.push(output_template);
            args.push(video_url);

            // Update status
            {
                let conn = task_db.conn();
                let _ = Download::set_status(&conn, dl_id, "downloading");
            }

        let ytdlp_path = match yt_dlp_binary_path(&app_clone) {
            Ok(p) => p,
            Err(e) => {
                let conn = task_db.conn();
                let _ = Download::set_status(&conn, dl_id, "failed");
                let _ = Download::set_result(&conn, dl_id, None, None, Some(&e));
                let _ = app_clone.emit(
                    "download-error",
                    DownloadError {
                        download_id: dl_id,
                        error: e,
                    },
                );
                return;
            }
        };
        let mut child = match tokio::process::Command::new(ytdlp_path)
                .args(&args)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
            {
                Ok(child) => child,
                Err(e) => {
                    let err_msg = format!("Ошибка запуска yt-dlp: {e}");
                    let conn = task_db.conn();
                    let _ = Download::set_status(&conn, dl_id, "failed");
                    let _ = Download::set_result(&conn, dl_id, None, None, Some(&err_msg));
                    let _ = app_clone.emit(
                        "download-error",
                        DownloadError {
                            download_id: dl_id,
                            error: err_msg,
                        },
                    );
                    continue;
                }
            };

            let stdout = child.stdout.take().expect("stdout was piped");
            let stderr = child.stderr.take().expect("stderr was piped");
            active_downloads().lock().unwrap().insert(dl_id, child);

            let reader = tokio::io::BufReader::new(stdout);
            let mut lines = reader.lines();

            let stderr_reader = tokio::io::BufReader::new(stderr);
            let mut stderr_lines = stderr_reader.lines();
            let mut stderr_buf = String::new();

            let mut last_destination = String::new();
            let mut merger_destination = String::new();

            loop {
                tokio::select! {
                    line = lines.next_line() => {
                        match line {
                            Ok(Some(line)) => {
                                if let Some((percent, speed, eta)) = parse_progress_line(&line) {
                                    let _ = app_clone.emit(
                                        "download-progress",
                                        DownloadProgress {
                                            download_id: dl_id,
                                            percent,
                                            speed,
                                            eta,
                                        },
                                    );
                                }
                                if line.contains("[download] Destination:") {
                                    if let Some((_, path)) = line.split_once("Destination: ") {
                                        last_destination = path.trim().to_string();
                                    }
                                }
                                if line.contains("[Merger] Merging formats into") {
                                    if let Some(rest) = line.split_once("[Merger] Merging formats into \"") {
                                        if let Some(path) = rest.1.strip_suffix('"') {
                                            merger_destination = path.trim().to_string();
                                        }
                                    }
                                }
                            }
                            Ok(None) => break,
                            Err(_) => break,
                        }
                    }
                    line = stderr_lines.next_line() => {
                        if let Ok(Some(line)) = line {
                            if !line.trim().is_empty() {
                                stderr_buf.push_str(&line);
                                stderr_buf.push('\n');
                            }
                        }
                    }
                }
            }

            while let Ok(Some(line)) = stderr_lines.next_line().await {
                if !line.trim().is_empty() {
                    stderr_buf.push_str(&line);
                    stderr_buf.push('\n');
                }
            }

            let child = {
                let mut map = active_downloads().lock().unwrap();
                map.remove(&dl_id)
            };
            let status = if let Some(mut child) = child {
                child.wait().await
            } else {
                continue;
            };

            match status {
                Ok(exit_status) if exit_status.success() => {
                    let file_path = if !merger_destination.is_empty() {
                        merger_destination
                    } else if !last_destination.is_empty() {
                        last_destination
                    } else {
                        String::new()
                    };

                    let file_size = if !file_path.is_empty() {
                        std::fs::metadata(&file_path).ok().map(|m| m.len() as i64)
                    } else {
                        None
                    };

                    let conn = task_db.conn();
                    let _ = Download::set_status(&conn, dl_id, "completed");
                    let _ = Download::set_result(&conn, dl_id, Some(&file_path), file_size, None);

                    let _ = app_clone.emit(
                        "download-complete",
                        DownloadComplete {
                            download_id: dl_id,
                            file_path,
                            file_size,
                        },
                    );
                }
                Ok(_) => {
                    let err_msg = if !stderr_buf.trim().is_empty() {
                        categorize_ytdlp_error(&stderr_buf)
                    } else {
                        "yt-dlp завершился с ошибкой".to_string()
                    };
                    let conn = task_db.conn();
                    let _ = Download::set_status(&conn, dl_id, "failed");
                    let _ = Download::set_result(&conn, dl_id, None, None, Some(&err_msg));
                    let _ = app_clone.emit(
                        "download-error",
                        DownloadError {
                            download_id: dl_id,
                            error: err_msg,
                        },
                    );
                }
                Err(e) => {
                    let err_msg = format!("Ошибка ожидания yt-dlp: {e}");
                    let conn = task_db.conn();
                    let _ = Download::set_status(&conn, dl_id, "failed");
                    let _ = Download::set_result(&conn, dl_id, None, None, Some(&err_msg));
                    let _ = app_clone.emit(
                        "download-error",
                        DownloadError {
                            download_id: dl_id,
                            error: err_msg,
                        },
                    );
                }
            }
        }
    });

    Ok(count)
}
