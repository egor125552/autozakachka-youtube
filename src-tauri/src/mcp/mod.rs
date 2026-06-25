pub mod tools;

use std::sync::Arc;

use rmcp::transport::streamable_http_server::{
    session::local::LocalSessionManager,
    StreamableHttpServerConfig,
    StreamableHttpService,
};
use tauri::{AppHandle, Manager};
use tokio::sync::{oneshot, Mutex};
use tokio_util::sync::CancellationToken;

use tools::AutozakachkaMcpServer;

const MCP_PORT_START: u16 = 8800;
const MCP_PORT_END: u16 = 8809;

/// Running MCP server instance
struct RunningServer {
    task: tauri::async_runtime::JoinHandle<()>,
    cancellation_token: CancellationToken,
    port: u16,
}

/// State managed by Tauri
pub struct McpState {
    running: Arc<Mutex<Option<RunningServer>>>,
}

impl McpState {
    fn new() -> Self {
        Self {
            running: Arc::new(Mutex::new(None)),
        }
    }
}

/// Find an available port in the range MCP_PORT_START..MCP_PORT_END
async fn find_available_port() -> Result<u16, String> {
    for port in MCP_PORT_START..MCP_PORT_END {
        if tokio::net::TcpListener::bind(format!("127.0.0.1:{port}"))
            .await
            .is_ok()
        {
            return Ok(port);
        }
    }
    Err(format!(
        "No available port in range {MCP_PORT_START}..{MCP_PORT_END}"
    ))
}

/// Start the MCP HTTP server
async fn start_server(ct: CancellationToken, ready: oneshot::Sender<Result<u16, String>>) {
    let port = match find_available_port().await {
        Ok(p) => p,
        Err(msg) => {
            log::error!("Failed to find available port: {msg}");
            let _ = ready.send(Err(msg));
            return;
        }
    };

    let service = StreamableHttpService::new(
        || Ok(AutozakachkaMcpServer::new()),
        LocalSessionManager::default().into(),
        StreamableHttpServerConfig::default().with_cancellation_token(ct.child_token()),
    );

    let router = axum::Router::new().nest_service("/mcp", service);

    let addr = format!("127.0.0.1:{port}");
    let tcp_listener = match tokio::net::TcpListener::bind(&addr).await {
        Ok(l) => l,
        Err(msg) => {
            log::error!("Failed to bind MCP server on {addr}: {msg}");
            let _ = ready.send(Err(format!("Failed to bind: {msg}")));
            return;
        }
    };

    log::info!("MCP server listening on http://{addr}/mcp");
    let _ = ready.send(Ok(port));

    let _ = axum::serve(tcp_listener, router)
        .with_graceful_shutdown(async move {
            ct.cancelled().await;
        })
        .await;

    log::info!("MCP server stopped");
}

/// Initialize MCP state in the Tauri app
pub fn init_mcp(app_handle: AppHandle) {
    let state = McpState::new();
    app_handle.manage(state);
}

/// Tauri command to start the MCP server
#[tauri::command]
pub async fn mcp_start(state: tauri::State<'_, McpState>) -> Result<u16, String> {
    let mut guard = state.running.lock().await;
    if let Some(server) = guard.as_ref() {
        log::info!("MCP server already running on port {}", server.port);
        return Ok(server.port);
    }

    log::info!("Starting MCP server");
    let ct = CancellationToken::new();
    let (ready_tx, ready_rx) = oneshot::channel();
    let task = tauri::async_runtime::spawn(start_server(ct.clone(), ready_tx));

    match ready_rx.await {
        Ok(Ok(port)) => {
            *guard = Some(RunningServer {
                task,
                cancellation_token: ct,
                port,
            });
            Ok(port)
        }
        Ok(Err(message)) => Err(message),
        Err(_) => Err("MCP server task exited before reporting ready".into()),
    }
}

/// Tauri command to stop the MCP server
#[tauri::command]
pub async fn mcp_stop(state: tauri::State<'_, McpState>) -> Result<(), String> {
    let mut guard = state.running.lock().await;
    if let Some(server) = guard.take() {
        log::info!("Stopping MCP server");
        server.cancellation_token.cancel();
        let _ = server.task.await;
    } else {
        log::info!("MCP server already stopped");
    }
    Ok(())
}
