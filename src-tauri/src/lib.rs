mod actions;
mod indexer;
mod query;
mod types;

use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Manager, State, WindowEvent,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use indexer::AppEngine;
use types::{
    DiskPartition, IndexStatus, MountedDrive, PreviewPayload, SearchRequest, SearchResponse,
    TrovConfig,
};

#[tauri::command]
async fn search_files(
    engine: State<'_, AppEngine>,
    request: SearchRequest,
) -> Result<SearchResponse, String> {
    Ok(engine.search(request).await)
}

#[tauri::command]
fn get_status(engine: State<'_, AppEngine>) -> IndexStatus {
    engine.status()
}

#[tauri::command]
fn trigger_rescan(engine: State<'_, AppEngine>) {
    let eng = engine.inner().clone();
    std::thread::spawn(move || {
        let dirs = eng.rescan_sync();
        eng.start_watcher(dirs);
    });
}

#[tauri::command]
fn get_config(engine: State<'_, AppEngine>) -> TrovConfig {
    engine.config.read().map(|c| c.clone()).unwrap_or_default()
}

#[tauri::command]
fn save_config(
    app: tauri::AppHandle,
    engine: State<'_, AppEngine>,
    config: TrovConfig,
) -> Result<(), String> {
    let prev_shortcut = engine
        .config
        .read()
        .map(|c| c.shortcut.clone())
        .unwrap_or_else(|_| "Ctrl+Alt+Space".to_string());
    let next_shortcut = config.shortcut.clone();
    engine.update_config(config)?;
    if prev_shortcut != next_shortcut {
        let _ = app.global_shortcut().unregister(prev_shortcut.as_str());
        let bound = app.global_shortcut().register(next_shortcut.as_str()).is_ok();
        if let Ok(mut b) = engine.shortcut_bound.write() {
            *b = bound;
        }
    }
    Ok(())
}

#[tauri::command]
fn open_file_item(path: String) -> Result<(), String> {
    actions::open_file(&path)
}

#[tauri::command]
fn open_containing_folder(path: String) -> Result<(), String> {
    actions::open_folder(&path)
}

#[tauri::command]
fn open_in_terminal(path: String) -> Result<(), String> {
    actions::open_terminal(&path)
}

#[tauri::command]
fn preview_file_item(path: String) -> PreviewPayload {
    actions::read_preview(&path)
}

#[tauri::command]
fn trash_file_item(engine: State<'_, AppEngine>, path: String) -> Result<(), String> {
    actions::move_to_trash(&path)?;
    engine.remove_from_index(&path);
    Ok(())
}

#[tauri::command]
fn get_mounted_drives(engine: State<'_, AppEngine>) -> Vec<MountedDrive> {
    engine.mounted_drives()
}

#[tauri::command]
fn get_disk_partitions(engine: State<'_, AppEngine>) -> Vec<DiskPartition> {
    engine.list_disk_partitions()
}

#[tauri::command]
async fn mount_disk_partition(
    engine: State<'_, AppEngine>,
    device: String,
) -> Result<String, String> {
    let eng = engine.inner().clone();
    tokio::task::spawn_blocking(move || eng.mount_and_index_disk(&device))
        .await
        .map_err(|e| format!("Mount task failed: {e}"))?
}

fn toggle_window(app: &tauri::AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let visible = win.is_visible().unwrap_or(true);
        let minimized = win.is_minimized().unwrap_or(false);
        let focused = win.is_focused().unwrap_or(false);
        if visible && !minimized && focused {
            let _ = win.hide();
        } else {
            let _ = win.show();
            let _ = win.unminimize();
            let _ = win.set_focus();
        }
    }
}

fn show_window(app: &tauri::AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let engine = AppEngine::new();
    let engine_for_setup = engine.clone();
    let engine_for_close = engine.clone();

    tauri::Builder::default()
        .manage(engine)
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(move |app, _shortcut, event| {
                    if event.state == ShortcutState::Pressed {
                        toggle_window(app);
                    }
                })
                .build(),
        )
        .setup(move |app| {
            engine_for_setup.set_app_handle(app.handle().clone());
            engine_for_setup.start();

            let show_i = MenuItem::with_id(app, "show", "Show Trov", true, None::<&str>)?;
            let rescan_i = MenuItem::with_id(app, "rescan", "Rebuild Index", true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", "Quit Trov", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_i, &rescan_i, &quit_i])?;

            let tray_engine = engine_for_setup.clone();
            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("Trov")
                .on_menu_event(move |app, event| match event.id.as_ref() {
                    "show" => show_window(app),
                    "rescan" => {
                        let eng = tray_engine.clone();
                        std::thread::spawn(move || {
                            let dirs = eng.rescan_sync();
                            eng.start_watcher(dirs);
                        });
                    }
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
                        toggle_window(tray.app_handle());
                    }
                });

            if let Some(icon) = app.default_window_icon().cloned() {
                tray_builder = tray_builder.icon(icon);
            }
            let _ = tray_builder.build(app);

            let shortcut_str = engine_for_setup
                .config
                .read()
                .map(|c| c.shortcut.clone())
                .unwrap_or_else(|_| "Ctrl+Alt+Space".to_string());

            if app.global_shortcut().register(shortcut_str.as_str()).is_ok() {
                if let Ok(mut b) = engine_for_setup.shortcut_bound.write() {
                    *b = true;
                }
            }

            Ok(())
        })
        .on_window_event(move |window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let hide = engine_for_close
                    .config
                    .read()
                    .map(|c| c.hide_to_tray)
                    .unwrap_or(false);
                if hide {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            search_files,
            get_status,
            trigger_rescan,
            get_config,
            save_config,
            open_file_item,
            open_containing_folder,
            open_in_terminal,
            preview_file_item,
            trash_file_item,
            get_mounted_drives,
            get_disk_partitions,
            mount_disk_partition,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Trov");
}
