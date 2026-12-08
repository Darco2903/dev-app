use tauri::State;

use crate::state::AppState;
use crate::tunnel::{locate::find_cloudflared, status::TunnelStatus};

#[tauri::command]
pub async fn tunnel_start(
    state: State<'_, AppState>,
    token: String,
    cloudflared_path: Option<String>,
) -> Result<(), String> {
    state.tunnel.start(token, cloudflared_path).await
}

#[tauri::command]
pub async fn tunnel_stop(state: State<'_, AppState>) -> Result<(), String> {
    state.tunnel.stop().await
}

#[tauri::command]
pub async fn tunnel_status(state: State<'_, AppState>) -> Result<TunnelStatus, String> {
    Ok(state.tunnel.status().await)
}

/// The cloudflared path found automatically (PATH + usual install folders), if any.
#[tauri::command]
pub fn tunnel_detect_path() -> Option<String> {
    find_cloudflared(None).map(|path| path.to_string_lossy().into_owned())
}
