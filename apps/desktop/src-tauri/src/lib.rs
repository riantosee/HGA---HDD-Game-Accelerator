use std::path::PathBuf;
use std::sync::Arc;

use hga_core::{
    ActivityLogEntry, AppSettings, BenchmarkRun, CacheCondition, DetectedGame, DriveInfo,
    EngineHealth, GameEntry, GameProfileDetail, GameProfileSummary, MediaKind, PreloadPlan,
    PreloadProgress, RegisterGameRequest, RevalidationReport, RunningGameState,
    StorageBenchmarkComparison, SystemSnapshot,
};
use hga_engine::HgaEngine;
use tauri::{Manager, State};
use tracing_subscriber::EnvFilter;

pub struct AppState {
    engine: Arc<HgaEngine>,
}

fn map_err(e: hga_core::HgaError) -> String {
    e.to_string()
}

#[tauri::command]
fn get_engine_health(state: State<'_, AppState>) -> Result<EngineHealth, String> {
    state.engine.get_health().map_err(map_err)
}

#[tauri::command]
fn get_system_snapshot(state: State<'_, AppState>) -> Result<SystemSnapshot, String> {
    state.engine.get_system_snapshot().map_err(map_err)
}

#[tauri::command]
fn get_drives(state: State<'_, AppState>) -> Result<Vec<DriveInfo>, String> {
    state.engine.get_drives().map_err(map_err)
}

#[tauri::command]
fn set_drive_override(
    state: State<'_, AppState>,
    drive_letter: String,
    media_kind: Option<MediaKind>,
) -> Result<Vec<DriveInfo>, String> {
    state
        .engine
        .set_drive_override(&drive_letter, media_kind)
        .map_err(map_err)
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    state.engine.get_settings().map_err(map_err)
}

#[tauri::command]
fn update_settings(
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<AppSettings, String> {
    state.engine.update_settings(settings).map_err(map_err)
}

#[tauri::command]
fn list_games(state: State<'_, AppState>) -> Result<Vec<GameEntry>, String> {
    state.engine.list_games().map_err(map_err)
}

#[tauri::command]
fn register_game(
    state: State<'_, AppState>,
    request: RegisterGameRequest,
) -> Result<GameEntry, String> {
    state.engine.register_game(request).map_err(map_err)
}

#[tauri::command]
fn set_game_enabled(
    state: State<'_, AppState>,
    id: String,
    enabled: bool,
) -> Result<GameEntry, String> {
    state.engine.set_game_enabled(&id, enabled).map_err(map_err)
}

#[tauri::command]
fn update_game_launch_args(
    state: State<'_, AppState>,
    id: String,
    launch_args: String,
) -> Result<GameEntry, String> {
    state
        .engine
        .update_game_launch_args(&id, launch_args)
        .map_err(map_err)
}

#[tauri::command]
fn remove_game(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.engine.remove_game(&id).map_err(map_err)
}

#[tauri::command]
fn launch_game(state: State<'_, AppState>, id: String) -> Result<RunningGameState, String> {
    state.engine.launch_game(&id).map_err(map_err)
}

#[tauri::command]
fn list_running_games(state: State<'_, AppState>) -> Result<Vec<RunningGameState>, String> {
    state.engine.list_running_games().map_err(map_err)
}

#[tauri::command]
fn browse_game_executable() -> Option<String> {
    HgaEngine::browse_game_executable()
}

#[tauri::command]
fn browse_games_folder() -> Option<String> {
    HgaEngine::browse_games_folder()
}

#[tauri::command]
fn discover_games(state: State<'_, AppState>) -> Result<Vec<DetectedGame>, String> {
    state.engine.discover_games().map_err(map_err)
}

#[tauri::command]
fn scan_games_folder(
    state: State<'_, AppState>,
    folder_path: String,
) -> Result<Vec<DetectedGame>, String> {
    state
        .engine
        .scan_games_folder(&folder_path)
        .map_err(map_err)
}

#[tauri::command]
fn scan_game_profile(
    state: State<'_, AppState>,
    game_id: String,
) -> Result<GameProfileSummary, String> {
    state.engine.scan_game_profile(&game_id).map_err(map_err)
}

#[tauri::command]
fn revalidate_game_profile(
    state: State<'_, AppState>,
    game_id: String,
) -> Result<RevalidationReport, String> {
    state
        .engine
        .revalidate_game_profile(&game_id)
        .map_err(map_err)
}

#[tauri::command]
fn get_game_profile(
    state: State<'_, AppState>,
    game_id: String,
    limit: Option<usize>,
) -> Result<GameProfileDetail, String> {
    state
        .engine
        .get_game_profile(&game_id, limit.unwrap_or(100))
        .map_err(map_err)
}

#[tauri::command]
fn run_etw_profile(
    state: State<'_, AppState>,
    game_id: String,
    duration_secs: Option<u64>,
) -> Result<GameProfileSummary, String> {
    state
        .engine
        .run_etw_profile(&game_id, duration_secs.unwrap_or(15))
        .map_err(map_err)
}

#[tauri::command]
fn preview_preload_plan(
    state: State<'_, AppState>,
    game_id: String,
) -> Result<PreloadPlan, String> {
    state.engine.preview_preload_plan(&game_id).map_err(map_err)
}

#[tauri::command]
fn start_preload(
    state: State<'_, AppState>,
    game_id: String,
) -> Result<PreloadProgress, String> {
    state.engine.start_preload(&game_id).map_err(map_err)
}

#[tauri::command]
fn cancel_preload(state: State<'_, AppState>) -> PreloadProgress {
    state.engine.cancel_preload()
}

#[tauri::command]
fn clear_preload_ledger(state: State<'_, AppState>) {
    state.engine.clear_preload_ledger();
}

#[tauri::command]
fn get_preload_progress(state: State<'_, AppState>) -> PreloadProgress {
    state.engine.get_preload_progress()
}

#[tauri::command]
async fn run_storage_benchmark(
    state: State<'_, AppState>,
    game_id: String,
    max_mb: Option<u64>,
) -> Result<StorageBenchmarkComparison, String> {
    let engine = state.engine.clone();
    let limit = max_mb.unwrap_or(32);
    tauri::async_runtime::spawn_blocking(move || engine.run_storage_benchmark(&game_id, limit))
        .await
        .map_err(|e| e.to_string())?
        .map_err(map_err)
}

#[tauri::command]
async fn run_launch_benchmark(
    state: State<'_, AppState>,
    game_id: String,
    observe_secs: Option<u64>,
    cache_condition: Option<CacheCondition>,
) -> Result<BenchmarkRun, String> {
    let engine = state.engine.clone();
    let secs = observe_secs.unwrap_or(10);
    tauri::async_runtime::spawn_blocking(move || {
        engine.run_launch_benchmark(&game_id, secs, cache_condition)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(map_err)
}

#[tauri::command]
fn list_benchmarks(
    state: State<'_, AppState>,
    game_id: Option<String>,
    limit: Option<usize>,
) -> Result<Vec<BenchmarkRun>, String> {
    state
        .engine
        .list_benchmarks(game_id.as_deref(), limit.unwrap_or(50))
        .map_err(map_err)
}

#[tauri::command]
fn list_logs(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> Result<Vec<ActivityLogEntry>, String> {
    state
        .engine
        .list_logs(limit.unwrap_or(150))
        .map_err(map_err)
}

#[tauri::command]
fn clear_logs(state: State<'_, AppState>) -> Result<(), String> {
    state.engine.clear_logs().map_err(map_err)
}

fn resolve_db_path(app: &tauri::App) -> PathBuf {
    app.path()
        .app_local_data_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("hga.db")
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .try_init();

    tauri::Builder::default()
        .setup(|app| {
            let db_path = resolve_db_path(app);
            let engine = HgaEngine::open(&db_path)
                .map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?;
            app.manage(AppState {
                engine: Arc::new(engine),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_engine_health,
            get_system_snapshot,
            get_drives,
            set_drive_override,
            get_settings,
            update_settings,
            list_games,
            register_game,
            set_game_enabled,
            update_game_launch_args,
            remove_game,
            launch_game,
            list_running_games,
            browse_game_executable,
            browse_games_folder,
            discover_games,
            scan_games_folder,
            scan_game_profile,
            revalidate_game_profile,
            get_game_profile,
            run_etw_profile,
            preview_preload_plan,
            start_preload,
            cancel_preload,
            clear_preload_ledger,
            get_preload_progress,
            run_storage_benchmark,
            run_launch_benchmark,
            list_benchmarks,
            list_logs,
            clear_logs,
        ])
        .run(tauri::generate_context!())
        .expect("error while running HDD Game Accelerator");
}
