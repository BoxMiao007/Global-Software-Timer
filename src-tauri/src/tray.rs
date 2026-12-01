use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    App, AppHandle, Manager, PhysicalPosition, PhysicalSize,
};

pub fn setup_tray(app: &App) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "打开仪表盘", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &quit])?;

    TrayIconBuilder::new()
        .icon(tauri::include_image!("./icons/tray.png"))
        .tooltip("全局软件计时器")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => reveal_main_window(app),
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
                reveal_main_window(tray.app_handle());
            }
        })
        .build(app)?;

    Ok(())
}

/// Brings the dashboard back: shows the existing window, or rebuilds it when
/// `轻量模式` released it. Building a webview window must not happen inside a
/// webview2 event handler (it deadlocks on Windows, wry#583), so a missing window
/// is rebuilt on a separate thread.
pub(crate) fn reveal_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
        return;
    }

    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(error) = create_main_window(&app) {
            eprintln!("could not reopen the dashboard: {error}");
        }
    });
}

/// Rebuilds the main window from its `tauri.conf.json` entry, with the same
/// `main` label (the capability file matches windows by that label) and the icon,
/// text size and geometry it had before being released.
fn create_main_window(app: &AppHandle) -> Result<(), String> {
    let config = app
        .config()
        .app
        .windows
        .iter()
        .find(|window| window.label == "main")
        .cloned()
        .ok_or_else(|| "tauri.conf.json has no main window entry".to_string())?;
    let window = tauri::WebviewWindowBuilder::from_config(app, &config)
        .map_err(|error| error.to_string())?
        .build()
        .map_err(|error| error.to_string())?;

    #[cfg(windows)]
    if let Err(error) = crate::window_icon::apply(&window) {
        eprintln!("could not set the taskbar icon: {error}");
    }

    let (text_size, geometry) = {
        let state = app.state::<crate::app_state::AppState>();
        let tracker = crate::app_state::lock_tracker(&state.tracker);
        let store = tracker.store();
        (
            crate::commands::app_settings_from_store(store)
                .map(|settings| settings.text_size)
                .ok(),
            crate::commands::stored_main_window_geometry(store),
        )
    };
    if let Some(size) = text_size {
        crate::commands::apply_text_size(&window, size);
    }
    if let Some(geometry) = geometry {
        restore_geometry(&window, geometry);
    }

    Ok(())
}

/// Puts a rebuilt window back where it was, unless that place is off every
/// monitor (a monitor was unplugged, say): then only the size is restored.
fn restore_geometry(window: &tauri::WebviewWindow, geometry: crate::commands::WindowGeometry) {
    let _ = window.set_size(PhysicalSize::new(geometry.width, geometry.height));
    let on_screen = window
        .available_monitors()
        .map(|monitors| {
            monitors.iter().any(|monitor| {
                let origin = monitor.position();
                let size = monitor.size();
                let right = origin.x.saturating_add(size.width as i32);
                let bottom = origin.y.saturating_add(size.height as i32);
                let window_right = geometry.x.saturating_add(geometry.width as i32);
                let window_bottom = geometry.y.saturating_add(geometry.height as i32);
                geometry.x < right && window_right > origin.x && geometry.y < bottom && window_bottom > origin.y
            })
        })
        .unwrap_or(false);
    if on_screen {
        let _ = window.set_position(PhysicalPosition::new(geometry.x, geometry.y));
    }
    if geometry.maximized {
        let _ = window.maximize();
    }
}
