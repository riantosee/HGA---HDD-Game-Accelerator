use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use chrono::Utc;
use hga_core::{
    AppSettings, DiskBusyState, HgaError, MemoryPressure, PreloadPlan, PreloadProgress,
    PreloadStatus, ProfileFileEntry, Result,
};
use hga_monitor::SystemMonitor;
use hga_preloader::{build_preload_plan, idle_progress, warm_candidate, SessionCacheLedger};
use hga_windows::BackgroundIoGuard;

const GUARDRAIL_CHECK_INTERVAL: Duration = Duration::from_millis(250);
const MAX_DISK_PAUSE_WAIT: Duration = Duration::from_secs(20);

#[derive(Clone)]
struct ActiveJobControl {
    cancel_user: Arc<AtomicBool>,
    cancel_game_started: Arc<AtomicBool>,
}

/// Adaptive preload scheduler enforcing conservative RAM guardrails, disk busy throttling,
/// user cancellation, and automatic stop when a registered game starts.
pub struct AdaptiveScheduler {
    progress: Arc<Mutex<PreloadProgress>>,
    ledger: Arc<Mutex<SessionCacheLedger>>,
    active: Arc<Mutex<Option<ActiveJobControl>>>,
}

impl AdaptiveScheduler {
    pub fn new() -> Self {
        Self {
            progress: Arc::new(Mutex::new(idle_progress())),
            ledger: Arc::new(Mutex::new(SessionCacheLedger::new())),
            active: Arc::new(Mutex::new(None)),
        }
    }

    pub fn current_progress(&self) -> PreloadProgress {
        self.progress
            .lock()
            .map(|p| p.clone())
            .unwrap_or_else(|_| idle_progress())
    }

    pub fn status(&self) -> PreloadStatus {
        self.current_progress().status
    }

    pub fn is_running(&self) -> bool {
        self.active.lock().map(|a| a.is_some()).unwrap_or(false)
    }

    pub fn clear_ledger(&self) {
        if let Ok(mut ledger) = self.ledger.lock() {
            ledger.clear();
        }
    }

    pub fn ledger_count(&self) -> usize {
        self.ledger.lock().map(|l| l.len()).unwrap_or(0)
    }

    /// Computes a real-time preload plan without touching disk content yet.
    pub fn preview_plan(
        &self,
        game_id: &str,
        game_name: &str,
        profile_files: &[ProfileFileEntry],
        settings: &AppSettings,
        monitor: &SystemMonitor,
    ) -> Result<PreloadPlan> {
        let mem = monitor.sample_memory(settings)?;
        let ledger = self
            .ledger
            .lock()
            .map_err(|_| HgaError::Internal("Ledger lock poisoned".into()))?;
        Ok(build_preload_plan(
            game_id,
            game_name,
            profile_files,
            &mem,
            &ledger,
        ))
    }

    /// Cancels an active preload job immediately.
    pub fn cancel(&self, reason: Option<&str>) -> PreloadProgress {
        if let Ok(guard) = self.active.lock() {
            if let Some(ctrl) = guard.as_ref() {
                ctrl.cancel_user.store(true, Ordering::SeqCst);
            }
        }
        if let Ok(mut p) = self.progress.lock() {
            if matches!(
                p.status,
                PreloadStatus::Planning
                    | PreloadStatus::Running
                    | PreloadStatus::Throttled
                    | PreloadStatus::PausedMemory
                    | PreloadStatus::PausedDisk
            ) {
                p.status = PreloadStatus::Cancelled;
                p.reason = Some(reason.unwrap_or("Cancelled by user").to_string());
                p.updated_at_ms = Utc::now().timestamp_millis();
            }
            return p.clone();
        }
        idle_progress()
    }

    /// Aborts any running startup preload because a registered game started.
    pub fn abort_for_game_start(&self, game_name: &str) -> bool {
        let had_active = if let Ok(guard) = self.active.lock() {
            if let Some(ctrl) = guard.as_ref() {
                ctrl.cancel_game_started.store(true, Ordering::SeqCst);
                ctrl.cancel_user.store(true, Ordering::SeqCst);
                true
            } else {
                false
            }
        } else {
            false
        };

        if had_active {
            if let Ok(mut p) = self.progress.lock() {
                p.status = PreloadStatus::AbortedGameStarted;
                p.reason = Some(format!(
                    "Stopped automatically because '{}' started",
                    game_name
                ));
                p.updated_at_ms = Utc::now().timestamp_millis();
            }
        }
        had_active
    }

    /// Starts a bounded asynchronous adaptive preload job for a user-selected game.
    pub fn start_job<F, G>(
        &self,
        job_id: String,
        plan: PreloadPlan,
        physical_disk_number: Option<u32>,
        settings: AppSettings,
        monitor: Arc<SystemMonitor>,
        is_any_game_running: F,
        on_finish: G,
    ) -> Result<PreloadProgress>
    where
        F: Fn() -> Option<String> + Send + 'static,
        G: FnOnce(PreloadProgress) + Send + 'static,
    {
        if self.is_running() {
            return Err(HgaError::Validation(
                "A preload job is already running; cancel it before starting another".into(),
            ));
        }

        if plan.budget_bytes == 0 || plan.memory_pressure == MemoryPressure::Critical {
            let now = Utc::now().timestamp_millis();
            let paused = PreloadProgress {
                job_id: Some(job_id),
                game_id: Some(plan.game_id),
                game_name: Some(plan.game_name),
                status: PreloadStatus::PausedMemory,
                files_total: 0,
                files_completed: 0,
                files_skipped_fresh: plan.skipped_fresh_files,
                bytes_budget: 0,
                bytes_planned: 0,
                bytes_read: 0,
                current_file: None,
                throughput_mbps: 0.0,
                started_at_ms: Some(now),
                updated_at_ms: now,
                reason: Some(
                    "Memory pressure protection active: available RAM is below conservative headroom"
                        .into(),
                ),
            };
            if let Ok(mut p) = self.progress.lock() {
                *p = paused.clone();
            }
            return Ok(paused);
        }

        let now = Utc::now().timestamp_millis();
        if plan.candidates.is_empty() {
            let done = PreloadProgress {
                job_id: Some(job_id),
                game_id: Some(plan.game_id),
                game_name: Some(plan.game_name),
                status: PreloadStatus::Completed,
                files_total: 0,
                files_completed: 0,
                files_skipped_fresh: plan.skipped_fresh_files,
                bytes_budget: plan.budget_bytes,
                bytes_planned: 0,
                bytes_read: 0,
                current_file: None,
                throughput_mbps: 0.0,
                started_at_ms: Some(now),
                updated_at_ms: now,
                reason: Some(if plan.skipped_fresh_files > 0 {
                    format!(
                        "All {} candidate files were already warmed in this session",
                        plan.skipped_fresh_files
                    )
                } else {
                    "No valid candidate files found in profile".into()
                }),
            };
            if let Ok(mut p) = self.progress.lock() {
                *p = done.clone();
            }
            return Ok(done);
        }

        let initial = PreloadProgress {
            job_id: Some(job_id),
            game_id: Some(plan.game_id.clone()),
            game_name: Some(plan.game_name.clone()),
            status: PreloadStatus::Running,
            files_total: plan.candidates.len(),
            files_completed: 0,
            files_skipped_fresh: plan.skipped_fresh_files,
            bytes_budget: plan.budget_bytes,
            bytes_planned: plan.planned_bytes,
            bytes_read: 0,
            current_file: None,
            throughput_mbps: 0.0,
            started_at_ms: Some(now),
            updated_at_ms: now,
            reason: None,
        };

        let cancel_user = Arc::new(AtomicBool::new(false));
        let cancel_game_started = Arc::new(AtomicBool::new(false));
        let ctrl = ActiveJobControl {
            cancel_user: cancel_user.clone(),
            cancel_game_started: cancel_game_started.clone(),
        };

        if let Ok(mut a) = self.active.lock() {
            *a = Some(ctrl);
        }
        if let Ok(mut p) = self.progress.lock() {
            *p = initial.clone();
        }

        let progress_arc = self.progress.clone();
        let ledger_arc = self.ledger.clone();
        let active_arc = self.active.clone();

        thread::Builder::new()
            .name("hga-preloader-worker".into())
            .spawn(move || {
                let _bg_io = BackgroundIoGuard::enter();
                let started = Instant::now();
                let mut last_guard_check = Instant::now() - GUARDRAIL_CHECK_INTERVAL;
                let mut total_read = 0u64;
                let chunk_bytes = (settings.read_chunk_kb as usize).clamp(128, 2048) * 1024;
                let mut final_status = PreloadStatus::Completed;
                let mut final_reason: Option<String> = None;

                'files: for candidate in &plan.candidates {
                    if cancel_user.load(Ordering::SeqCst) {
                        final_status = if cancel_game_started.load(Ordering::SeqCst) {
                            PreloadStatus::AbortedGameStarted
                        } else {
                            PreloadStatus::Cancelled
                        };
                        break;
                    }

                    if settings.auto_stop_on_game_launch {
                        if let Some(running_name) = is_any_game_running() {
                            cancel_game_started.store(true, Ordering::SeqCst);
                            cancel_user.store(true, Ordering::SeqCst);
                            final_status = PreloadStatus::AbortedGameStarted;
                            final_reason = Some(format!(
                                "Stopped automatically because '{}' started",
                                running_name
                            ));
                            break;
                        }
                    }

                    if let Ok(mut p) = progress_arc.lock() {
                        p.current_file = Some(candidate.file_path.clone());
                        p.updated_at_ms = Utc::now().timestamp_millis();
                    }

                    let mut aborted_mem = false;
                    let mut file_bytes_read = 0u64;
                    let read_res =
                        warm_candidate(candidate, chunk_bytes, &cancel_user, |chunk| {
                            total_read = total_read.saturating_add(chunk);
                            file_bytes_read = file_bytes_read.saturating_add(chunk);

                            let elapsed_secs = started.elapsed().as_secs_f64().max(0.001);
                            let mbps = (total_read as f64 / (1024.0 * 1024.0)) / elapsed_secs;
                            if let Ok(mut p) = progress_arc.lock() {
                                p.bytes_read = total_read;
                                p.throughput_mbps = (mbps * 10.0).round() / 10.0;
                                p.updated_at_ms = Utc::now().timestamp_millis();
                            }

                            if last_guard_check.elapsed() >= GUARDRAIL_CHECK_INTERVAL {
                                last_guard_check = Instant::now();

                                if settings.auto_stop_on_game_launch {
                                    if let Some(running_name) = is_any_game_running() {
                                        cancel_game_started.store(true, Ordering::SeqCst);
                                        cancel_user.store(true, Ordering::SeqCst);
                                        return Err(HgaError::Cancelled(format!(
                                            "Game '{}' started",
                                            running_name
                                        )));
                                    }
                                }

                                // 1. Memory pressure protection
                                if let Ok(mem) = monitor.sample_memory(&settings) {
                                    if mem.pressure == MemoryPressure::Critical
                                        || mem.recommended_preload_budget_bytes == 0
                                    {
                                        aborted_mem = true;
                                        return Err(HgaError::Cancelled(
                                            "Memory pressure reached critical threshold".into(),
                                        ));
                                    }
                                }

                                // 2. Disk busy adaptation
                                let (total_disk, disks) = monitor.sample_disks(&settings);
                                let disk = physical_disk_number
                                    .and_then(|num| {
                                        disks.iter().find(|d| d.physical_disk_number == Some(num))
                                    })
                                    .unwrap_or(&total_disk);

                                match disk.busy_state {
                                    DiskBusyState::Busy => {
                                        if let Ok(mut p) = progress_arc.lock() {
                                            p.status = PreloadStatus::PausedDisk;
                                            p.reason = Some(format!(
                                                "Waiting for busy disk ({:.0}% active)",
                                                disk.disk_time_pct
                                            ));
                                        }
                                        let pause_start = Instant::now();
                                        while pause_start.elapsed() < MAX_DISK_PAUSE_WAIT {
                                            if cancel_user.load(Ordering::SeqCst) {
                                                return Err(HgaError::Cancelled("Cancelled".into()));
                                            }
                                            thread::sleep(Duration::from_millis(250));
                                            let (t2, ds2) = monitor.sample_disks(&settings);
                                            let d2 = physical_disk_number
                                                .and_then(|num| {
                                                    ds2.iter()
                                                        .find(|d| d.physical_disk_number == Some(num))
                                                })
                                                .unwrap_or(&t2);
                                            if d2.busy_state != DiskBusyState::Busy {
                                                break;
                                            }
                                        }
                                        if let Ok(mut p) = progress_arc.lock() {
                                            if p.status == PreloadStatus::PausedDisk {
                                                p.status = PreloadStatus::Running;
                                                p.reason = None;
                                            }
                                        }
                                    }
                                    DiskBusyState::Moderate => {
                                        if let Ok(mut p) = progress_arc.lock() {
                                            p.status = PreloadStatus::Throttled;
                                            p.reason = Some("Throttled due to moderate disk load".into());
                                        }
                                        thread::sleep(Duration::from_millis(25));
                                    }
                                    DiskBusyState::Idle => {
                                        if let Ok(mut p) = progress_arc.lock() {
                                            if p.status == PreloadStatus::Throttled {
                                                p.status = PreloadStatus::Running;
                                                p.reason = None;
                                            }
                                        }
                                    }
                                }
                            }
                            Ok(())
                        });

                    match read_res {
                        Ok(_) => {
                            if let Ok(mut ledger) = ledger_arc.lock() {
                                ledger.record(
                                    &candidate.file_path,
                                    candidate.file_size,
                                    candidate.mtime_unix,
                                    candidate.offset_bytes,
                                    file_bytes_read,
                                    Utc::now().timestamp_millis(),
                                );
                            }
                            if let Ok(mut p) = progress_arc.lock() {
                                p.files_completed += 1;
                                p.updated_at_ms = Utc::now().timestamp_millis();
                            }
                        }
                        Err(HgaError::Cancelled(msg)) => {
                            if aborted_mem {
                                final_status = PreloadStatus::PausedMemory;
                                final_reason = Some(msg);
                            } else if cancel_game_started.load(Ordering::SeqCst) {
                                final_status = PreloadStatus::AbortedGameStarted;
                                final_reason = Some(msg);
                            } else {
                                final_status = PreloadStatus::Cancelled;
                                final_reason = Some("Cancelled by user".into());
                            }
                            break 'files;
                        }
                        Err(err) => {
                            // Log single-file access error (e.g. locked file) and continue safely
                            tracing::warn!(
                                "Skipping file during preload ({}): {err}",
                                candidate.file_path
                            );
                        }
                    }
                }

                let elapsed_secs = started.elapsed().as_secs_f64().max(0.001);
                let final_mbps = (total_read as f64 / (1024.0 * 1024.0)) / elapsed_secs;
                let final_progress = if let Ok(mut p) = progress_arc.lock() {
                    p.status = final_status;
                    p.current_file = None;
                    p.bytes_read = total_read;
                    p.throughput_mbps = (final_mbps * 10.0).round() / 10.0;
                    p.updated_at_ms = Utc::now().timestamp_millis();
                    if final_reason.is_some() {
                        p.reason = final_reason;
                    } else if final_status == PreloadStatus::Completed {
                        p.reason = Some(format!(
                            "Warmed {} files ({:.1} MiB) into Windows Standby List",
                            p.files_completed,
                            total_read as f64 / (1024.0 * 1024.0)
                        ));
                    }
                    p.clone()
                } else {
                    idle_progress()
                };

                if let Ok(mut a) = active_arc.lock() {
                    *a = None;
                }
                on_finish(final_progress);
            })
            .map_err(|e| HgaError::Internal(format!("Failed to spawn preloader worker: {e}")))?;

        Ok(initial)
    }
}

impl Default for AdaptiveScheduler {
    fn default() -> Self {
        Self::new()
    }
}
