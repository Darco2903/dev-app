use crate::browser::{self, BrowserInfo, BrowserKind};

/// Browsers installed on this machine, in display order.
#[tauri::command]
pub fn browser_list() -> Vec<BrowserInfo> {
    browser::installed().into_iter().map(BrowserKind::info).collect()
}

/// Opens `https://<hostname>`; the hostname is validated in Rust.
#[tauri::command]
pub async fn browser_open(kind: BrowserKind, private: bool, hostname: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || browser::open(kind, private, &hostname))
        .await
        .map_err(|e| e.to_string())?
}
