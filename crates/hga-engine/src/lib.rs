pub mod discovery;
pub mod game_manager;

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Instant;

use game_manager::GameManager;
use hga_benchmark::BenchmarkEngine;
use hga_core::{
    ActivityLogEntry, AppSettings, BenchmarkRun, CacheCondition, DetectedGame, DriveInfo,
    EngineHealth, GameEntry, GameProfileDetail, GameProfileSummary, HgaError, LogLevel, MediaKind,
    PreloadPlan, PreloadProgress, RegisterGameRequest, Result, RevalidationReport,
    RunningGameState, StorageBenchmarkComparison, SystemSnapshot,
};
use hga_monitor::SystemMonitor;
use hga_profiler::GameProfiler;
use hga_scheduler::AdaptiveScheduler;
use hga_storage::Storage;
use hga_windows::is_process_elevated;

/// Central application façade uniting Windows telemetry, SQLite storage, game management,
/// profiling, preloading, scheduling, and benchmarking behind a clean typed boundary.
pub struct HgaEngine {
    storage: Arc<Storage>,
    monitor: Arc<SystemMonitor>,
    game_manager: Arc<GameManager>,
    profiler: GameProfiler,
    scheduler: AdaptiveScheduler,
    benchmark: BenchmarkEngine,
    started_at: Instant,
}

impl HgaEngine {
    pub fn open<P: AsRef<Path>>(db_path: P) -> Result<Self> {
        let storage = Arc::new(Storage::open(db_path)?);
        let monitor = Arc::new(SystemMonitor::new());
        let engine = Self {
            storage,
            monitor,
            game_manager: Arc::new(GameManager::new()),
            profiler: GameProfiler::new(),
            scheduler: AdaptiveScheduler::new(),
            benchmark: BenchmarkEngine::new(),
            started_at: Instant::now(),
        };
        engine.log(
            LogLevel::Info,
            "engine",
            &format!(
                "HGA Engine started (elevated={}, db={})",
                is_process_elevated(),
                engine.storage.db_path().display()
            ),
        );
        Ok(engine)
    }

    pub fn open_in_memory() -> Result<Self> {
        let storage = Arc::new(Storage::open_in_memory()?);
        let monitor = Arc::new(SystemMonitor::new());
        Ok(Self {
            storage,
            monitor,
            game_manager: Arc::new(GameManager::new()),
            profiler: GameProfiler::new(),
            scheduler: AdaptiveScheduler::new(),
            benchmark: BenchmarkEngine::new(),
            started_at: Instant::now(),
        })
    }

    pub fn storage(&self) -> &Storage {
        &self.storage
    }

    pub fn monitor(&self) -> &SystemMonitor {
        &self.monitor
    }

    pub fn profiler(&self) -> &GameProfiler {
        &self.profiler
    }

    pub fn log(&self, level: LogLevel, module: &str, message: &str) {
        match level {
            LogLevel::Debug => tracing::debug!(module, "{message}"),
            LogLevel::Info => tracing::info!(module, "{message}"),
            LogLevel::Warn => tracing::warn!(module, "{message}"),
            LogLevel::Error => tracing::error!(module, "{message}"),
        }
        let _ = self.storage.append_log(level, module, message);
    }

    // --- Settings & Telemetry ---

    pub fn get_settings(&self) -> Result<AppSettings> {
        self.storage.get_settings()
    }

    pub fn update_settings(&self, settings: AppSettings) -> Result<AppSettings> {
        let saved = self.storage.save_settings(&settings)?;
        self.log(
            LogLevel::Info,
            "settings",
            &format!(
                "Updated settings (mode={:?}, budget={}%, min_free={} MiB, pause_mem={}%, pause_disk={:.0}%)",
                saved.optimization_mode,
                saved.max_ram_budget_pct,
                saved.min_free_ram_mb,
                saved.pause_memory_load_pct,
                saved.pause_disk_util_pct
            ),
        );
        Ok(saved)
    }

    pub fn get_drives(&self) -> Result<Vec<DriveInfo>> {
        let overrides = self.storage.get_drive_overrides()?;
        self.monitor.detect_drives(&overrides)
    }

    pub fn set_drive_override(
        &self,
        drive_letter: &str,
        media_kind: Option<MediaKind>,
    ) -> Result<Vec<DriveInfo>> {
        self.storage.set_drive_override(drive_letter, media_kind)?;
        let drives = self.get_drives()?;
        if let Some(d) = drives
            .iter()
            .find(|d| d.drive_letter.eq_ignore_ascii_case(drive_letter.trim_end_matches(':')))
        {
            let _ = self
                .storage
                .update_game_media_for_drive(&d.drive_letter, d.effective_media);
        }
        self.log(
            LogLevel::Info,
            "storage",
            &format!(
                "Drive {} media override set to {:?}",
                drive_letter, media_kind
            ),
        );
        Ok(drives)
    }

    pub fn get_system_snapshot(&self) -> Result<SystemSnapshot> {
        let settings = self.storage.get_settings()?;
        let overrides = self.storage.get_drive_overrides()?;
        self.monitor.collect_snapshot(&settings, &overrides)
    }

    pub fn get_health(&self) -> Result<EngineHealth> {
        let drives = self.get_drives()?;
        let hdd_count = drives
            .iter()
            .filter(|d| d.effective_media == MediaKind::Hdd)
            .count();
        let games = self.storage.list_games()?;
        Ok(EngineHealth {
            version: env!("CARGO_PKG_VERSION").to_string(),
            is_elevated: is_process_elevated(),
            db_path: self.storage.db_path().display().to_string(),
            hdd_count,
            registered_games: games.len(),
            scheduler_status: self.scheduler.status(),
            uptime_secs: self.started_at.elapsed().as_secs(),
        })
    }

    // --- Phase 2: Game Management ---

    pub fn register_game(&self, req: RegisterGameRequest) -> Result<GameEntry> {
        let drives = self.get_drives()?;
        let entry = self.game_manager.build_game_entry(req, &drives)?;
        self.storage.insert_game(&entry)?;
        self.log(
            LogLevel::Info,
            "games",
            &format!(
                "Registered game '{}' on {}:\\ ({:?}) -> {}",
                entry.name, entry.drive_letter, entry.effective_media, entry.exe_path
            ),
        );
        Ok(entry)
    }

    pub fn list_games(&self) -> Result<Vec<GameEntry>> {
        self.storage.list_games()
    }

    pub fn get_game(&self, id: &str) -> Result<GameEntry> {
        self.storage
            .get_game(id)?
            .ok_or_else(|| HgaError::NotFound(format!("Game {id}")))
    }

    pub fn set_game_enabled(&self, id: &str, enabled: bool) -> Result<GameEntry> {
        self.storage.update_game_enabled(id, enabled)?;
        let game = self.get_game(id)?;
        self.log(
            LogLevel::Info,
            "games",
            &format!(
                "Game '{}' acceleration {}",
                game.name,
                if enabled { "enabled" } else { "disabled" }
            ),
        );
        Ok(game)
    }

    pub fn update_game_launch_args(&self, id: &str, launch_args: String) -> Result<GameEntry> {
        let trimmed = launch_args.trim().to_string();
        self.storage.update_game_launch_args(id, &trimmed)?;
        let game = self.get_game(id)?;
        self.log(
            LogLevel::Info,
            "games",
            &format!("Updated launch args for '{}'", game.name),
        );
        Ok(game)
    }

    pub fn remove_game(&self, id: &str) -> Result<()> {
        let game = self.get_game(id)?;
        self.storage.delete_game(id)?;
        self.log(
            LogLevel::Info,
            "games",
            &format!("Removed game '{}' from library", game.name),
        );
        Ok(())
    }

    pub fn launch_game(&self, id: &str) -> Result<RunningGameState> {
        let game = self.get_game(id)?;
        let settings = self.storage.get_settings()?;
        if settings.auto_stop_on_game_launch && self.scheduler.abort_for_game_start(&game.name) {
            self.log(
                LogLevel::Info,
                "scheduler",
                &format!(
                    "Aborted active preload before launching '{}' to free HDD bandwidth",
                    game.name
                ),
            );
        }
        let running = self.game_manager.launch(&game)?;
        let _ = self.storage.update_game_last_played(&game.id);
        self.log(
            LogLevel::Info,
            "launcher",
            &format!("Launched '{}' (PID {})", game.name, running.pid),
        );
        Ok(running)
    }

    pub fn list_running_games(&self) -> Result<Vec<RunningGameState>> {
        let games = self.storage.list_games()?;
        Ok(self.game_manager.detect_running_games(&games))
    }

    pub fn browse_game_executable() -> Option<String> {
        hga_windows::pick_executable_dialog()
    }

    pub fn browse_games_folder() -> Option<String> {
        hga_windows::pick_folder_dialog()
    }

    pub fn discover_games(&self) -> Result<Vec<DetectedGame>> {
        let drives = self.get_drives()?;
        let existing = self.storage.list_games()?;
        let found = discovery::discover_installed_games(&drives, &existing);
        self.log(
            LogLevel::Info,
            "discovery",
            &format!(
                "Auto-detected {} installed game(s) from Steam/Epic libraries",
                found.len()
            ),
        );
        Ok(found)
    }

    pub fn scan_games_folder(&self, folder_path: &str) -> Result<Vec<DetectedGame>> {
        let drives = self.get_drives()?;
        let existing = self.storage.list_games()?;
        let found = discovery::scan_custom_folder(Path::new(folder_path), &drives, &existing)?;
        self.log(
            LogLevel::Info,
            "discovery",
            &format!(
                "Scanned folder '{}': detected {} game(s)",
                folder_path,
                found.len()
            ),
        );
        Ok(found)
    }

    // --- Phase 3: Profiling Engine ---

    pub fn scan_game_profile(&self, game_id: &str) -> Result<GameProfileSummary> {
        let game = self.get_game(game_id)?;
        let summary = self.profiler.scan_tier1(&self.storage, &game)?;
        self.log(
            LogLevel::Info,
            "profiler",
            &format!(
                "Tier-1 scanned '{}': {} valid files ({:.1} MiB profiled)",
                game.name,
                summary.valid_files,
                summary.total_bytes as f64 / (1024.0 * 1024.0)
            ),
        );
        Ok(summary)
    }

    pub fn revalidate_game_profile(&self, game_id: &str) -> Result<RevalidationReport> {
        let game = self.get_game(game_id)?;
        let report = self.profiler.revalidate(&self.storage, &game.id)?;
        self.log(
            LogLevel::Info,
            "profiler",
            &format!(
                "Revalidated '{}': checked={}, valid={}, updated={}, invalidated={}",
                game.name, report.checked, report.valid, report.updated, report.invalidated
            ),
        );
        Ok(report)
    }

    pub fn get_game_profile(&self, game_id: &str, limit: usize) -> Result<GameProfileDetail> {
        let _ = self.get_game(game_id)?;
        self.profiler.detail(&self.storage, game_id, limit)
    }

    pub fn run_etw_profile(
        &self,
        game_id: &str,
        duration_secs: u64,
    ) -> Result<GameProfileSummary> {
        let settings = self.storage.get_settings()?;
        if !settings.enable_etw_when_elevated {
            return Err(HgaError::Validation(
                "ETW profiling is disabled in Settings".into(),
            ));
        }
        let game = self.get_game(game_id)?;
        let running = self.list_running_games()?;
        let target_pid = running
            .into_iter()
            .find(|r| r.game_id == game.id)
            .map(|r| r.pid);
        let summary =
            self.profiler
                .capture_etw(&self.storage, &game, target_pid, duration_secs)?;
        self.log(
            LogLevel::Info,
            "profiler",
            &format!(
                "ETW captured '{}' ({}s, pid={:?}): {} valid files",
                game.name, duration_secs, target_pid, summary.valid_files
            ),
        );
        Ok(summary)
    }

    // --- Phase 4: Cache Engine & Adaptive Preloading ---

    pub fn preview_preload_plan(&self, game_id: &str) -> Result<PreloadPlan> {
        let game = self.get_game(game_id)?;
        let mut files = self.storage.get_profile_files(&game.id, 400)?;
        if files.is_empty() {
            let _ = self.scan_game_profile(&game.id)?;
            files = self.storage.get_profile_files(&game.id, 400)?;
        }
        let settings = self.storage.get_settings()?;
        self.scheduler
            .preview_plan(&game.id, &game.name, &files, &settings, &self.monitor)
    }

    pub fn start_preload(&self, game_id: &str) -> Result<PreloadProgress> {
        let game = self.get_game(game_id)?;
        if !game.enabled {
            return Err(HgaError::Validation(format!(
                "Game '{}' is disabled in Game Library",
                game.name
            )));
        }

        let settings = self.storage.get_settings()?;
        if settings.auto_stop_on_game_launch {
            let running = self.list_running_games()?;
            if let Some(active) = running.first() {
                return Err(HgaError::Validation(format!(
                    "Preloading blocked while registered game '{}' (PID {}) is running",
                    active.game_name, active.pid
                )));
            }
        }

        let plan = self.preview_preload_plan(&game.id)?;
        let drives = self.get_drives()?;
        let phys_disk = drives
            .iter()
            .find(|d| d.drive_letter.eq_ignore_ascii_case(&game.drive_letter))
            .and_then(|d| d.physical_disk_number);

        let job_id = game_manager::generate_id("preload");
        self.log(
            LogLevel::Info,
            "preloader",
            &format!(
                "Starting preload for '{}': {} files ({:.1} MiB planned / {:.1} MiB budget, {} skipped fresh)",
                game.name,
                plan.candidates.len(),
                plan.planned_bytes as f64 / (1024.0 * 1024.0),
                plan.budget_bytes as f64 / (1024.0 * 1024.0),
                plan.skipped_fresh_files
            ),
        );

        let storage_for_check = self.storage.clone();
        let gm_for_check = self.game_manager.clone();
        let storage_for_log = self.storage.clone();
        let game_name_log = game.name.clone();

        self.scheduler.start_job(
            job_id,
            plan,
            phys_disk,
            settings,
            self.monitor.clone(),
            move || {
                let games = storage_for_check.list_games().ok()?;
                gm_for_check
                    .detect_running_games(&games)
                    .into_iter()
                    .next()
                    .map(|g| g.game_name)
            },
            move |final_prog| {
                let _ = storage_for_log.append_log(
                    LogLevel::Info,
                    "preloader",
                    &format!(
                        "Preload finished for '{}': status={:?}, read={:.1} MiB ({:.1} MB/s), files={}/{}",
                        game_name_log,
                        final_prog.status,
                        final_prog.bytes_read as f64 / (1024.0 * 1024.0),
                        final_prog.throughput_mbps,
                        final_prog.files_completed,
                        final_prog.files_total
                    ),
                );
            },
        )
    }

    pub fn cancel_preload(&self) -> PreloadProgress {
        let prog = self.scheduler.cancel(Some("Cancelled by user"));
        self.log(LogLevel::Warn, "preloader", "User cancelled active preload job");
        prog
    }

    pub fn clear_preload_ledger(&self) {
        self.scheduler.clear_ledger();
        self.log(
            LogLevel::Info,
            "preloader",
            "Cleared in-session preload freshness ledger",
        );
    }

    pub fn get_preload_progress(&self) -> PreloadProgress {
        self.scheduler.current_progress()
    }

    // --- Phase 5: Benchmark Engine ---

    pub fn run_storage_benchmark(
        &self,
        game_id: &str,
        max_mb: u64,
    ) -> Result<StorageBenchmarkComparison> {
        if self.scheduler.is_running() {
            return Err(HgaError::Validation(
                "Cancel active preload before running a storage benchmark".into(),
            ));
        }

        let game = self.get_game(game_id)?;
        let mut files = self.storage.get_profile_files(&game.id, 400)?;
        if files.is_empty() {
            let _ = self.scan_game_profile(&game.id)?;
            files = self.storage.get_profile_files(&game.id, 400)?;
        }

        let settings = self.storage.get_settings()?;
        let drives = self.get_drives()?;
        let phys_disk = drives
            .iter()
            .find(|d| d.drive_letter.eq_ignore_ascii_case(&game.drive_letter))
            .and_then(|d| d.physical_disk_number);

        let cancel = AtomicBool::new(false);
        let comparison = self.benchmark.run_storage_microbenchmark(
            &self.storage,
            &self.monitor,
            &game,
            &files,
            phys_disk,
            &settings,
            max_mb,
            &cancel,
        )?;

        self.log(
            LogLevel::Info,
            "benchmark",
            &format!(
                "Storage benchmark '{}': Cold {} ms ({:.1} MB/s) vs Warm {} ms ({:.1} MB/s) => {:.2}x",
                game.name,
                comparison.cold.duration_ms,
                comparison.cold.throughput_mbps,
                comparison.warm.duration_ms,
                comparison.warm.throughput_mbps,
                comparison.speedup_ratio
            ),
        );
        Ok(comparison)
    }

    pub fn run_launch_benchmark(
        &self,
        game_id: &str,
        observe_secs: u64,
        cache_condition: Option<CacheCondition>,
    ) -> Result<BenchmarkRun> {
        let game = self.get_game(game_id)?;
        let condition = cache_condition.unwrap_or_else(|| {
            if self.scheduler.ledger_count() > 0 {
                CacheCondition::WarmPreloaded
            } else {
                CacheCondition::StandardRun
            }
        });
        let settings = self.storage.get_settings()?;
        let drives = self.get_drives()?;
        let phys_disk = drives
            .iter()
            .find(|d| d.drive_letter.eq_ignore_ascii_case(&game.drive_letter))
            .and_then(|d| d.physical_disk_number);

        let launched = self.launch_game(&game.id)?;
        let run = self.benchmark.observe_launch_telemetry(
            &self.storage,
            &self.monitor,
            &game,
            launched.pid,
            phys_disk,
            &settings,
            observe_secs,
            condition,
        )?;

        self.log(
            LogLevel::Info,
            "benchmark",
            &format!(
                "Launch telemetry '{}' ({:?}): {} ms, read {:.1} MiB, peak disk {:.0}%",
                game.name,
                run.cache_condition,
                run.duration_ms,
                run.bytes_read as f64 / (1024.0 * 1024.0),
                run.peak_disk_util_pct
            ),
        );
        Ok(run)
    }

    pub fn list_benchmarks(&self, game_id: Option<&str>, limit: usize) -> Result<Vec<BenchmarkRun>> {
        self.benchmark.history(&self.storage, game_id, limit)
    }

    pub fn list_logs(&self, limit: usize) -> Result<Vec<ActivityLogEntry>> {
        self.storage.list_logs(limit)
    }

    pub fn clear_logs(&self) -> Result<()> {
        self.storage.clear_logs()?;
        self.log(LogLevel::Info, "logs", "Activity log history cleared");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_windows_system_snapshot_and_drive_detection() {
        let engine = HgaEngine::open_in_memory().unwrap();
        let snap = engine.get_system_snapshot().unwrap();
        assert!(snap.memory.total_phys_bytes > 0);
        assert!(snap.memory.avail_phys_bytes > 0);
        assert!(!snap.drives.is_empty(), "Expected at least one fixed drive");
        assert!(snap.drives.iter().any(|d| d.drive_letter == "C"));
    }
}
