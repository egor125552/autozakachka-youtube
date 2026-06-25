pub mod db;
pub mod download;
pub mod mcp;

use tauri::Manager;
use std::path::PathBuf;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .setup(|app| {
            // Initialize database
            let db_path = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| PathBuf::from("."))
                .join("autozakachka.db");

            // Ensure parent directory exists
            if let Some(parent) = db_path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }

            let database = db::Database::new(&db_path).expect("Failed to initialize database");
            app.manage(database);

            // Initialize MCP state and start the MCP server
            let handle = app.handle().clone();
            mcp::init_mcp(handle.clone());

            // Auto-start MCP server
            let handle_clone = handle.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(500)).await;

                let state = handle_clone.state::<mcp::McpState>();
                match mcp::mcp_start(state).await {
                    Ok(port) => {
                        log::info!("MCP server started on port {port}");
                    }
                    Err(e) => {
                        log::warn!("Failed to auto-start MCP server: {e}");
                    }
                }
            });

            // Start auto-sync background loop (must be inside async_runtime)
            {
                let handle_for_sync = handle.clone();
                tauri::async_runtime::spawn(async move {
                    download::start_auto_sync_loop(handle_for_sync).await;
                });
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // MCP commands
            mcp::mcp_start,
            mcp::mcp_stop,
            // Download commands
            download::download_video,
            download::download_playlist,
            download::get_download_status,
            download::get_all_downloads,
            download::get_all_playlists,
            download::delete_download,
            download::delete_playlist,
            download::open_download_folder,
            download::cancel_download,
            download::get_download_folder,
            download::sync_playlist,
            download::get_default_format,
            download::set_default_format,
            download::get_auto_sync,
            download::set_auto_sync,
            download::toggle_auto_sync,
            download::get_auto_sync_interval,
            download::set_auto_sync_interval,
            download::get_mcp_server_status,
            download::fetch_video_info,
            download::retry_download,
            // Subtitle commands
            download::get_default_subtitles,
            download::set_default_subtitles,
            // Cookie commands
            download::get_cookies_enabled,
            download::set_cookies_enabled,
            download::get_cookie_browser,
            download::set_cookie_browser,
            download::load_cookies,
            download::get_cookies_file_path,
            download::set_cookies_file_path,
            // Resume interrupted downloads
            download::resume_pending_downloads,
            // MP3 bitrate commands
            download::get_default_mp3_bitrate,
            download::set_default_mp3_bitrate,
            // yt-dlp update commands
download::check_yt_dlp_version,
download::check_yt_dlp_update_available,
download::update_yt_dlp,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
