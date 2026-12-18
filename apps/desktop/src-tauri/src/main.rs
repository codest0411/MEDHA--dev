#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod broker;

use broker::{AppPreferences, BrokerState, SubmitResponse};
use medha_core::{MedhaError, TaskEvent, TaskRecord};
use medha_inference::ModelManifestEntry;
use medha_storage::{RedactedDiagnostics, Storage};
use std::sync::Mutex;
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Emitter, Manager, State,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

struct AppState {
    broker: Mutex<BrokerState>,
}

fn emit_events(app: &AppHandle, events: &[TaskEvent]) {
    for ev in events {
        let _ = app.emit("medha://task-event", ev);
    }
}

fn err_str(e: MedhaError) -> String {
    e.to_string()
}

#[tauri::command]
fn submit_text(
    app: AppHandle,
    state: State<'_, AppState>,
    command: String,
    override_folder: Option<String>,
) -> std::result::Result<SubmitResponse, String> {
    let mut broker = state
        .broker
        .lock()
        .map_err(|_| "BROKER_LOCK_FAILED: State mutex poisoned.".to_string())?;
    let resp = broker
        .submit_text(&command, override_folder.as_deref())
        .map_err(err_str)?;
    emit_events(&app, &resp.events);
    Ok(resp)
}

#[tauri::command]
fn update_draft(
    app: AppHandle,
    state: State<'_, AppState>,
    task_id: String,
    dest_name: String,
    draft_text: String,
) -> std::result::Result<SubmitResponse, String> {
    let mut broker = state
        .broker
        .lock()
        .map_err(|_| "BROKER_LOCK_FAILED: State mutex poisoned.".to_string())?;
    let resp = broker
        .update_draft(&task_id, &dest_name, &draft_text)
        .map_err(err_str)?;
    emit_events(&app, &resp.events);
    Ok(resp)
}

#[tauri::command]
fn begin_listening(state: State<'_, AppState>) -> std::result::Result<bool, String> {
    let mut broker = state
        .broker
        .lock()
        .map_err(|_| "BROKER_LOCK_FAILED".to_string())?;
    broker.is_listening = false;
    Err("MODEL_UNAVAILABLE: Local speech model (Stage 3) is not installed yet. Please type your command."
        .to_string())
}

#[tauri::command]
fn end_listening(state: State<'_, AppState>) -> std::result::Result<bool, String> {
    let mut broker = state
        .broker
        .lock()
        .map_err(|_| "BROKER_LOCK_FAILED".to_string())?;
    broker.is_listening = false;
    Ok(false)
}

#[tauri::command]
fn select_scope(
    app: AppHandle,
    state: State<'_, AppState>,
    task_id: String,
    scope_kind: String,
    folder_path: Option<String>,
) -> std::result::Result<SubmitResponse, String> {
    let mut broker = state
        .broker
        .lock()
        .map_err(|_| "BROKER_LOCK_FAILED".to_string())?;
    let current_cmd = broker
        .active_task
        .as_ref()
        .filter(|t| t.task_id == task_id)
        .map(|t| t.command_text.clone())
        .ok_or_else(|| "NOT_FOUND: Active task not found.".to_string())?;

    if scope_kind != "local_folder" {
        return Err("STAGE_NOT_IMPLEMENTED: Screen capture scope selection opens in Stage 4.".to_string());
    }
    let resp = broker
        .submit_text(&current_cmd, folder_path.as_deref())
        .map_err(err_str)?;
    emit_events(&app, &resp.events);
    Ok(resp)
}

#[tauri::command]
fn approve_plan(
    app: AppHandle,
    state: State<'_, AppState>,
    task_id: String,
    token_id: String,
) -> std::result::Result<SubmitResponse, String> {
    let mut broker = state
        .broker
        .lock()
        .map_err(|_| "BROKER_LOCK_FAILED".to_string())?;
    let resp = broker.approve_plan(&task_id, &token_id).map_err(err_str)?;
    emit_events(&app, &resp.events);
    Ok(resp)
}

#[tauri::command]
fn cancel_task(
    app: AppHandle,
    state: State<'_, AppState>,
    task_id: Option<String>,
) -> std::result::Result<Option<SubmitResponse>, String> {
    let mut broker = state
        .broker
        .lock()
        .map_err(|_| "BROKER_LOCK_FAILED".to_string())?;
    let resp = broker.cancel_task(task_id.as_deref()).map_err(err_str)?;
    if let Some(ref r) = resp {
        emit_events(&app, &r.events);
    }
    Ok(resp)
}

#[tauri::command]
fn get_task(
    state: State<'_, AppState>,
    task_id: String,
) -> std::result::Result<Option<TaskRecord>, String> {
    let broker = state
        .broker
        .lock()
        .map_err(|_| "BROKER_LOCK_FAILED".to_string())?;
    Ok(broker
        .active_task
        .as_ref()
        .filter(|t| t.task_id == task_id)
        .cloned())
}

#[tauri::command]
fn open_result(
    state: State<'_, AppState>,
    result_id: String,
    action: String,
) -> std::result::Result<String, String> {
    let broker = state
        .broker
        .lock()
        .map_err(|_| "BROKER_LOCK_FAILED".to_string())?;
    broker.open_result(&result_id, &action).map_err(err_str)
}

#[tauri::command]
fn clear_history(state: State<'_, AppState>) -> std::result::Result<usize, String> {
    let broker = state
        .broker
        .lock()
        .map_err(|_| "BROKER_LOCK_FAILED".to_string())?;
    broker.clear_history().map_err(err_str)
}

#[tauri::command]
fn get_preferences(state: State<'_, AppState>) -> std::result::Result<AppPreferences, String> {
    let broker = state
        .broker
        .lock()
        .map_err(|_| "BROKER_LOCK_FAILED".to_string())?;
    broker.load_preferences().map_err(err_str)
}

#[tauri::command]
fn save_preferences(
    state: State<'_, AppState>,
    prefs: AppPreferences,
) -> std::result::Result<AppPreferences, String> {
    let broker = state
        .broker
        .lock()
        .map_err(|_| "BROKER_LOCK_FAILED".to_string())?;
    broker.save_preferences(&prefs).map_err(err_str)
}

#[tauri::command]
fn list_model_catalog(
    state: State<'_, AppState>,
) -> std::result::Result<Vec<ModelManifestEntry>, String> {
    let broker = state
        .broker
        .lock()
        .map_err(|_| "BROKER_LOCK_FAILED".to_string())?;
    Ok(broker.model_catalog.clone())
}

#[tauri::command]
fn export_redacted_diagnostics(
    state: State<'_, AppState>,
) -> std::result::Result<RedactedDiagnostics, String> {
    let broker = state
        .broker
        .lock()
        .map_err(|_| "BROKER_LOCK_FAILED".to_string())?;
    broker.diagnostics().map_err(err_str)
}

fn toggle_palette_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let visible = win.is_visible().unwrap_or(false);
        if visible {
            let _ = win.hide();
        } else {
            let _ = win.show();
            let _ = win.set_focus();
        }
    }
}

fn trigger_emergency_stop(app: &AppHandle) {
    let state = app.state::<AppState>();
    if let Ok(mut broker) = state.broker.lock() {
        if let Ok(Some(resp)) = broker.cancel_task(None) {
            emit_events(app, &resp.events);
        }
    };
}

fn main() {
    let app = tauri::Builder::default()
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state == ShortcutState::Pressed {
                        let s = shortcut.to_string();
                        if s.contains("Pause") {
                            trigger_emergency_stop(app);
                        } else {
                            toggle_palette_window(app);
                        }
                    }
                })
                .build(),
        )
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let db_path = data_dir.join("medha.db");
            let storage = Storage::open(&db_path)?;
            app.manage(AppState {
                broker: Mutex::new(BrokerState::new(storage)),
            });

            // Tray menu fallback for launcher & emergency stop
            let show_item = MenuItem::with_id(app, "show", "Show M.E.D.H.A.", true, None::<&str>)?;
            let stop_item = MenuItem::with_id(app, "stop", "Emergency Stop", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit M.E.D.H.A.", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &stop_item, &quit_item])?;

            if let Some(icon) = app.default_window_icon().cloned() {
                let _tray = TrayIconBuilder::new()
                    .icon(icon)
                    .menu(&menu)
                    .on_menu_event(|app, event| match event.id.as_ref() {
                        "show" => toggle_palette_window(app),
                        "stop" => trigger_emergency_stop(app),
                        "quit" => app.exit(0),
                        _ => {}
                    })
                    .build(app)?;
            }

            // Register default shortcuts; conflicts are non-fatal (tray remains available).
            let _ = app.global_shortcut().register("Control+Space");
            let _ = app.global_shortcut().register("Control+Alt+Pause");

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            submit_text,
            update_draft,
            begin_listening,
            end_listening,
            select_scope,
            approve_plan,
            cancel_task,
            get_task,
            open_result,
            clear_history,
            get_preferences,
            save_preferences,
            list_model_catalog,
            export_redacted_diagnostics,
        ])
        .build(tauri::generate_context!());

    if let Ok(built) = app {
        built.run(|_app_handle, _event| {});
    }
}
