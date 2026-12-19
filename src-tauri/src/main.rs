#![windows_subsystem = "windows"]
mod audio;
mod discovery;
mod installer;
mod media;
mod metrics;
mod network;
mod system;
mod wireless;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Manager,
};
mod visibility;
#[tauri::command]
fn quit(app: tauri::AppHandle) {
    app.exit(0)
}
#[tauri::command]
fn island_pointer(window: tauri::WebviewWindow) -> Option<serde_json::Value> {
    use windows::Win32::{
        Foundation::{HWND, POINT},
        Graphics::Gdi::ScreenToClient,
        UI::WindowsAndMessaging::{GetCursorPos, IsWindowVisible},
    };
    let hwnd = HWND(window.hwnd().ok()?.0);
    let mut point = POINT::default();
    unsafe {
        if !IsWindowVisible(hwnd).as_bool()
            || GetCursorPos(&mut point).is_err()
            || !ScreenToClient(hwnd, &mut point).as_bool()
        {
            return None;
        }
    }
    Some(serde_json::json!({"x":point.x,"y":point.y}))
}
fn tray(app: &tauri::App) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Показать Index", true, None::<&str>)?;
    let hide = MenuItem::with_id(app, "hide", "Скрыть капсулу", true, None::<&str>)?;
    let exit = MenuItem::with_id(app, "quit", "Завершить Index", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &hide, &exit])?;
    TrayIconBuilder::new()
        .icon(app.default_window_icon().unwrap().clone())
        .tooltip("Index")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => visibility::manual(app, true),
            "hide" => visibility::manual(app, false),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|icon, event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                visibility::manual(icon.app_handle(), true)
            }
        })
        .build(app)?;
    Ok(())
}
fn main() {
    use windows::Win32::{
        Foundation::{GetLastError, ERROR_ALREADY_EXISTS},
        System::Threading::CreateMutexW,
    };
    let _instance = unsafe {
        let Ok(handle) = CreateMutexW(
            None,
            false,
            windows::core::w!("Local\\IndexIsland_Public_Desktop"),
        ) else {
            return;
        };
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        handle
    };
    tauri::Builder::default()
        .manage(visibility::Visibility::default())
        .invoke_handler(tauri::generate_handler![
            visibility::behavior,
            wireless::wireless,
            network::network_tools,
            system::system,
            system::request_radio,
            media::media,
            media::synced,
            media::forecast,
            media::cities,
            quit,
            island_pointer,
            metrics::metrics
        ])
        .setup(|app| {
            tray(app)?;
            audio::start(app.handle().clone());
            let win = app.get_webview_window("main").unwrap();
            if let Some(m) = win.primary_monitor()? {
                let s = m.scale_factor();
                win.set_position(tauri::PhysicalPosition::new(m.position().x, m.position().y))?;
                win.set_size(tauri::LogicalSize::new(
                    m.size().width as f64 / s,
                    (m.size().height as f64 / s - 45.).min(820.),
                ))?;
            }
            win.show()?;
            visibility::start(app.handle().clone());
            Ok(())
        })
        .on_window_event(|w, e| match e {
            tauri::WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                visibility::manual(w.app_handle(), false);
            }
            tauri::WindowEvent::Resized(_) if w.is_minimized().unwrap_or(false) => {
                let _ = w.unminimize();
            }
            _ => {}
        })
        .run(tauri::generate_context!())
        .expect("Index");
}
