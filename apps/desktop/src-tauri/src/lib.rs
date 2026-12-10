use std::path::PathBuf;
use std::sync::Mutex;

use aero_apk_parser::{inspect_apk, ApkMetadata};
use aero_core::{
    builtin_profiles, DeviceProfile, LibraryEntry, LibraryStore, PerformanceSnapshot,
    TelemetryCollector,
};
use aero_runtime::{LaunchConfig, RunningSession, RuntimeKind, RuntimeManager, RuntimeStatus};
use tauri::State;

pub struct AppState {
    pub runtimes: RuntimeManager,
    pub library: Mutex<LibraryStore>,
    pub telemetry: Mutex<TelemetryCollector>,
}

#[tauri::command]
async fn inspect_apk_file(path: String) -> Result<ApkMetadata, String> {
    tokio::task::spawn_blocking(move || inspect_apk(PathBuf::from(path)))
        .await
        .map_err(|e| format!("worker join error: {e}"))?
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn probe_runtimes(state: State<'_, AppState>) -> Result<Vec<RuntimeStatus>, String> {
    Ok(state.runtimes.probe_all().await)
}

#[tauri::command]
fn get_device_profiles() -> Vec<DeviceProfile> {
    builtin_profiles()
}

#[tauri::command]
fn get_library(state: State<'_, AppState>) -> Result<Vec<LibraryEntry>, String> {
    let store = state.library.lock().map_err(|e| e.to_string())?;
    Ok(store.list().to_vec())
}

#[tauri::command]
fn add_to_library(
    state: State<'_, AppState>,
    metadata: ApkMetadata,
    category: Option<String>,
) -> Result<LibraryEntry, String> {
    let mut store = state.library.lock().map_err(|e| e.to_string())?;
    store.upsert(metadata, category).map_err(|e| e.to_string())
}

#[tauri::command]
fn toggle_pin_app(state: State<'_, AppState>, package_name: String) -> Result<bool, String> {
    let mut store = state.library.lock().map_err(|e| e.to_string())?;
    store.toggle_pin(&package_name).map_err(|e| e.to_string())
}

#[tauri::command]
async fn uninstall_app(
    state: State<'_, AppState>,
    package_name: String,
    runtime: Option<RuntimeKind>,
) -> Result<bool, String> {
    if let Ok(engine) = match runtime {
        Some(kind) => state
            .runtimes
            .get(kind)
            .ok_or_else(|| aero_runtime::RuntimeError::Unavailable(format!("{kind:?}"))),
        None => state.runtimes.select_best().await,
    } {
        let _ = engine.uninstall_package(&package_name).await;
    }

    let mut store = state.library.lock().map_err(|e| e.to_string())?;
    store.remove(&package_name).map_err(|e| e.to_string())
}

#[tauri::command]
async fn install_and_launch_apk(
    state: State<'_, AppState>,
    apk_path: String,
    runtime: Option<RuntimeKind>,
    config: Option<LaunchConfig>,
) -> Result<RunningSession, String> {
    let path = PathBuf::from(&apk_path);
    let metadata = tokio::task::spawn_blocking(move || inspect_apk(path))
        .await
        .map_err(|e| format!("worker join error: {e}"))?
        .map_err(|e| e.to_string())?;

    let engine = match runtime {
        Some(kind) => state
            .runtimes
            .get(kind)
            .ok_or_else(|| format!("runtime {kind:?} not registered"))?,
        None => state
            .runtimes
            .select_best()
            .await
            .map_err(|e| e.to_string())?,
    };

    engine
        .install_apk(PathBuf::from(&apk_path).as_path())
        .await
        .map_err(|e| e.to_string())?;

    let launch_cfg = config.unwrap_or_default();
    let session = engine
        .launch_package(&metadata.package_name, &launch_cfg)
        .await
        .map_err(|e| e.to_string())?;

    if let Ok(mut store) = state.library.lock() {
        let _ = store.upsert(metadata.clone(), None);
        let _ = store.mark_launched(&metadata.package_name);
    }

    Ok(session)
}

#[tauri::command]
async fn push_file_to_runtime(
    state: State<'_, AppState>,
    local_path: String,
    runtime: Option<RuntimeKind>,
) -> Result<String, String> {
    let engine = match runtime {
        Some(kind) => state
            .runtimes
            .get(kind)
            .ok_or_else(|| format!("runtime {kind:?} not registered"))?,
        None => state
            .runtimes
            .select_best()
            .await
            .map_err(|e| e.to_string())?,
    };
    engine
        .push_file(PathBuf::from(local_path).as_path(), "/sdcard/Download")
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn sample_performance(
    state: State<'_, AppState>,
    target_fps: Option<u32>,
) -> Result<PerformanceSnapshot, String> {
    let mut collector = state.telemetry.lock().map_err(|e| e.to_string())?;
    Ok(collector.sample(target_fps.unwrap_or(120)))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter("aeroapk=info,aero_runtime=info")
        .init();

    let library = LibraryStore::open_default().expect("failed to initialize AeroAPK library store");

    let app_state = AppState {
        runtimes: RuntimeManager::new(),
        library: Mutex::new(library),
        telemetry: Mutex::new(TelemetryCollector::new()),
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            inspect_apk_file,
            probe_runtimes,
            get_device_profiles,
            get_library,
            add_to_library,
            toggle_pin_app,
            uninstall_app,
            install_and_launch_apk,
            push_file_to_runtime,
            sample_performance,
        ])
        .run(tauri::generate_context!())
        .expect("error while running AeroAPK");
}
