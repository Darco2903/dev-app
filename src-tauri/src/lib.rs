mod browser;
mod cloudflare;
mod commands;
mod state;
mod tunnel;

use commands::tray::TrayMenu;
use state::AppState;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, RunEvent, Runtime, WindowEvent,
};
use tunnel::runner::TunnelRunner;

fn show_main_window<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        // Must be registered first (Tauri docs): a second launch shows the running app instead.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show_main_window(app)))
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_window_state::Builder::new().build())
        .on_window_event(|window, event| match event {
            // Closing the window keeps the app (and the tunnel) running in the tray; Quit exits.
            WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                let _ = window.hide();
            }
            // Windows reports a 0x0 size when the window is minimized: hide it to the tray.
            #[cfg(windows)]
            WindowEvent::Resized(size) if size.width == 0 && size.height == 0 => {
                let _ = window.hide();
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            commands::tunnel::tunnel_start,
            commands::tunnel::tunnel_stop,
            commands::tunnel::tunnel_status,
            commands::tunnel::tunnel_detect_path,
            commands::cloudflare::init_cloudflare,
            commands::cloudflare::unset_cloudflare,
            commands::cloudflare::cloudflare_dns_list_dev,
            commands::browser::browser_list,
            commands::browser::browser_open,
            commands::tray::tray_set_labels,
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            let tunnel = TunnelRunner::new(move |status| {
                let _ = handle.emit("tunnel-status", status);
            });
            app.manage(AppState::new(tunnel));

            let show = MenuItem::with_id(app, "show", "Show", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &quit])?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "show" => show_main_window(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main_window(tray.app_handle());
                    }
                })
                .build(app)?;
            app.manage(TrayMenu { show, quit });

            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|app, event| match event {
        // Quit (tray menu, Cmd+Q): stop cloudflared before the process ends.
        RunEvent::Exit => {
            let state = app.state::<AppState>();
            let _ = tauri::async_runtime::block_on(state.tunnel.stop());
        }
        // macOS: clicking the Dock icon while the window is hidden shows it again.
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => show_main_window(app),
        _ => {}
    });
}
