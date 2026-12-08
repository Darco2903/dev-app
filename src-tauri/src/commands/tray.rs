use tauri::{menu::MenuItem, State, Wry};

/// Tray menu items whose labels follow the app language.
pub struct TrayMenu {
    pub show: MenuItem<Wry>,
    pub quit: MenuItem<Wry>,
}

#[tauri::command]
pub fn tray_set_labels(menu: State<'_, TrayMenu>, show: String, quit: String) -> Result<(), String> {
    menu.show.set_text(show).map_err(|e| e.to_string())?;
    menu.quit.set_text(quit).map_err(|e| e.to_string())
}
