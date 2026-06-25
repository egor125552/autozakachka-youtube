use rmcp::{
    handler::server::wrapper::Parameters,
    model::*,
    schemars,
    tool,
    tool_handler,
    tool_router,
    ErrorData as McpError,
    ServerHandler,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

// ── Task State ─────────────────────────────────────────────────────────────

/// State of a download/sync task
#[derive(Debug, Clone)]
pub struct TaskState {
    pub status: String,
    pub progress: f32,
    pub downloaded: u32,
    pub total: u32,
    pub error: Option<String>,
}

/// MCP server implementation for AutoZakachka YouTube
#[derive(Clone)]
#[allow(dead_code)]
pub struct AutozakachkaMcpServer {
    pub(crate) tool_router: rmcp::handler::server::router::tool::ToolRouter<Self>,
    pub(crate) tasks: Arc<RwLock<HashMap<String, TaskState>>>,
}

// ── Parameter structs ──────────────────────────────────────────────────────

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DownloadVideoParams {
    /// YouTube video URL or ID
    pub url: String,
    /// Output format (mp4, webm, mp3, etc.)
    #[serde(default = "default_format")]
    pub format: String,
}

fn default_format() -> String {
    "mp4".to_string()
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DownloadPlaylistParams {
    /// YouTube playlist URL or ID
    pub url: String,
    /// Output format (mp4, webm, mp3, etc.)
    #[serde(default = "default_format")]
    pub format: String,
    /// Limit number of videos to download (None = all)
    pub limit: Option<u32>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SyncPlaylistParams {
    /// YouTube playlist URL or ID
    pub url: String,
    /// Output format (mp4, webm, mp3, etc.)
    #[serde(default = "default_format")]
    pub format: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GetStatusParams {
    /// Optional task ID to check specific download status
    pub task_id: Option<String>,
}

// ── Output structs ─────────────────────────────────────────────────────────

#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct DownloadVideoResult {
    pub task_id: String,
    pub status: String,
    pub message: String,
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct DownloadPlaylistResult {
    pub task_id: String,
    pub status: String,
    pub video_count: Option<u32>,
    pub message: String,
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct SyncPlaylistResult {
    pub task_id: String,
    pub status: String,
    pub new_videos: u32,
    pub removed_videos: u32,
    pub message: String,
}

#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct TaskStatus {
    pub task_id: String,
    pub status: String,
    pub progress: Option<f32>,
    pub downloaded: Option<u32>,
    pub total: Option<u32>,
    pub error: Option<String>,
}

// ── ServerHandler impl ─────────────────────────────────────────────────────

#[tool_handler]
impl ServerHandler for AutozakachkaMcpServer {
    fn get_info(&self) -> ServerInfo {
        InitializeResult::new(ServerCapabilities::builder().enable_tools().build())
            .with_instructions(
                "AutoZakachka YouTube MCP server. Use download_video to download a single video, \
                 download_playlist for playlists, sync_playlist to keep playlists updated, \
                 and get_status to check download progress.",
            )
    }
}

// ── Tool implementations ───────────────────────────────────────────────────

#[tool_router]
impl AutozakachkaMcpServer {
    pub fn new() -> Self {
        Self {
            tool_router: Self::tool_router(),
            tasks: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    #[tool(
        name = "download_video",
        description = "Download a single YouTube video. Returns a task ID that can be used to track progress."
    )]
    pub async fn download_video(
        &self,
        Parameters(params): Parameters<DownloadVideoParams>,
    ) -> Result<CallToolResult, McpError> {
        let task_id = uuid::Uuid::new_v4().to_string();

        // Store initial task state
        {
            let mut tasks = self.tasks.write().await;
            tasks.insert(
                task_id.clone(),
                TaskState {
                    status: "queued".to_string(),
                    progress: 0.0,
                    downloaded: 0,
                    total: 1,
                    error: None,
                },
            );
        }

        let tasks = Arc::clone(&self.tasks);
        let task_id_clone = task_id.clone();
        let url = params.url.clone();
        let format = params.format.clone();

        // Spawn download task
        tokio::spawn(async move {
            // Update status to downloading
            {
                let mut t = tasks.write().await;
                if let Some(task) = t.get_mut(&task_id_clone) {
                    task.status = "downloading".to_string();
                }
            }

            // TODO: Implement actual yt-dlp download logic
            match Self::execute_download(&url, &format, &tasks, &task_id_clone).await {
                Ok(()) => {
                    let mut t = tasks.write().await;
                    if let Some(task) = t.get_mut(&task_id_clone) {
                        task.status = "completed".to_string();
                        task.progress = 100.0;
                        task.downloaded = 1;
                    }
                }
                Err(e) => {
                    let mut t = tasks.write().await;
                    if let Some(task) = t.get_mut(&task_id_clone) {
                        task.status = "failed".to_string();
                        task.error = Some(e);
                    }
                }
            }
        });

        let result = DownloadVideoResult {
            task_id,
            status: "queued".to_string(),
            message: format!("Download started for {}/{}", params.format, params.url),
        };

        Ok(CallToolResult::success(vec![Content::text(
            serde_json::to_string_pretty(&result).unwrap_or_default(),
        )]))
    }

    #[tool(
        name = "download_playlist",
        description = "Download all videos from a YouTube playlist. Returns a task ID for tracking."
    )]
    pub async fn download_playlist(
        &self,
        Parameters(params): Parameters<DownloadPlaylistParams>,
    ) -> Result<CallToolResult, McpError> {
        let task_id = uuid::Uuid::new_v4().to_string();

        // Store initial task state
        {
            let mut tasks = self.tasks.write().await;
            tasks.insert(
                task_id.clone(),
                TaskState {
                    status: "queued".to_string(),
                    progress: 0.0,
                    downloaded: 0,
                    total: 0,
                    error: None,
                },
            );
        }

        let tasks = Arc::clone(&self.tasks);
        let task_id_clone = task_id.clone();
        let url = params.url.clone();
        let format = params.format.clone();
        let limit = params.limit;

        // Spawn download task
        tokio::spawn(async move {
            // Update status to downloading
            {
                let mut t = tasks.write().await;
                if let Some(task) = t.get_mut(&task_id_clone) {
                    task.status = "downloading".to_string();
                }
            }

            // TODO: Implement actual yt-dlp playlist download logic
            match Self::execute_playlist_download(&url, &format, limit, &tasks, &task_id_clone)
                .await
            {
                Ok(()) => {
                    let mut t = tasks.write().await;
                    if let Some(task) = t.get_mut(&task_id_clone) {
                        task.status = "completed".to_string();
                        task.progress = 100.0;
                    }
                }
                Err(e) => {
                    let mut t = tasks.write().await;
                    if let Some(task) = t.get_mut(&task_id_clone) {
                        task.status = "failed".to_string();
                        task.error = Some(e);
                    }
                }
            }
        });

        let result = DownloadPlaylistResult {
            task_id,
            status: "queued".to_string(),
            video_count: params.limit,
            message: format!("Playlist download started for {}/{}", params.format, params.url),
        };

        Ok(CallToolResult::success(vec![Content::text(
            serde_json::to_string_pretty(&result).unwrap_or_default(),
        )]))
    }

    #[tool(
        name = "sync_playlist",
        description = "Sync a playlist - downloads new videos and updates metadata for existing ones."
    )]
    pub async fn sync_playlist(
        &self,
        Parameters(params): Parameters<SyncPlaylistParams>,
    ) -> Result<CallToolResult, McpError> {
        let task_id = uuid::Uuid::new_v4().to_string();

        // Store initial task state
        {
            let mut tasks = self.tasks.write().await;
            tasks.insert(
                task_id.clone(),
                TaskState {
                    status: "queued".to_string(),
                    progress: 0.0,
                    downloaded: 0,
                    total: 0,
                    error: None,
                },
            );
        }

        let tasks = Arc::clone(&self.tasks);
        let task_id_clone = task_id.clone();
        let url = params.url.clone();
        let format = params.format.clone();

        // Spawn sync task
        tokio::spawn(async move {
            // Update status to syncing
            {
                let mut t = tasks.write().await;
                if let Some(task) = t.get_mut(&task_id_clone) {
                    task.status = "syncing".to_string();
                }
            }

            // TODO: Implement actual playlist sync logic
            match Self::execute_playlist_sync(&url, &format, &tasks, &task_id_clone).await {
                Ok(()) => {
                    let mut t = tasks.write().await;
                    if let Some(task) = t.get_mut(&task_id_clone) {
                        task.status = "completed".to_string();
                        task.progress = 100.0;
                    }
                }
                Err(e) => {
                    let mut t = tasks.write().await;
                    if let Some(task) = t.get_mut(&task_id_clone) {
                        task.status = "failed".to_string();
                        task.error = Some(e);
                    }
                }
            }
        });

        let result = SyncPlaylistResult {
            task_id,
            status: "queued".to_string(),
            new_videos: 0,
            removed_videos: 0,
            message: format!("Playlist sync started for {}/{}", params.format, params.url),
        };

        Ok(CallToolResult::success(vec![Content::text(
            serde_json::to_string_pretty(&result).unwrap_or_default(),
        )]))
    }

    #[tool(
        name = "get_status",
        description = "Get the status of a download task or list all active tasks."
    )]
    pub async fn get_status(
        &self,
        Parameters(params): Parameters<GetStatusParams>,
    ) -> Result<CallToolResult, McpError> {
        let tasks = self.tasks.read().await;

        if let Some(task_id) = params.task_id {
            // Return specific task status
            match tasks.get(&task_id) {
                Some(task) => {
                    let status = TaskStatus {
                        task_id,
                        status: task.status.clone(),
                        progress: Some(task.progress),
                        downloaded: Some(task.downloaded),
                        total: Some(task.total),
                        error: task.error.clone(),
                    };
                    Ok(CallToolResult::success(vec![Content::text(
                        serde_json::to_string_pretty(&status).unwrap_or_default(),
                    )]))
                }
                None => Err(McpError::invalid_params("Task not found", None)),
            }
        } else {
            // Return all task statuses
            let statuses: Vec<TaskStatus> = tasks
                .iter()
                .map(|(id, task)| TaskStatus {
                    task_id: id.clone(),
                    status: task.status.clone(),
                    progress: Some(task.progress),
                    downloaded: Some(task.downloaded),
                    total: Some(task.total),
                    error: task.error.clone(),
                })
                .collect();

            Ok(CallToolResult::success(vec![Content::text(
                serde_json::to_string_pretty(&statuses).unwrap_or_default(),
            )]))
        }
    }
}

// ── Helper methods (private) ───────────────────────────────────────────────

impl AutozakachkaMcpServer {
    /// Execute a single video download using yt-dlp
    async fn execute_download(
        _url: &str,
        _format: &str,
        _tasks: &Arc<RwLock<HashMap<String, TaskState>>>,
        _task_id: &str,
    ) -> Result<(), String> {
        // TODO: Implement actual yt-dlp download logic
        // This is a placeholder that simulates the download
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        Ok(())
    }

    /// Execute a playlist download using yt-dlp
    async fn execute_playlist_download(
        _url: &str,
        _format: &str,
        _limit: Option<u32>,
        _tasks: &Arc<RwLock<HashMap<String, TaskState>>>,
        _task_id: &str,
    ) -> Result<(), String> {
        // TODO: Implement actual yt-dlp playlist download logic
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        Ok(())
    }

    /// Execute a playlist sync using yt-dlp
    async fn execute_playlist_sync(
        _url: &str,
        _format: &str,
        _tasks: &Arc<RwLock<HashMap<String, TaskState>>>,
        _task_id: &str,
    ) -> Result<(), String> {
        // TODO: Implement actual playlist sync logic
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        Ok(())
    }
}
