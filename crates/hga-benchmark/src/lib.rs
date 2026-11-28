use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use chrono::Utc;
use hga_core::{
    AppSettings, BenchmarkMode, BenchmarkRun, CacheCondition, GameEntry, HgaError,
    ProfileFileEntry, Result, StorageBenchmarkComparison,
};
use hga_monitor::SystemMonitor;
use hga_storage::Storage;
use hga_windows::{
    is_process_alive, query_process_telemetry, read_file_sequential_cached,
    read_file_unbuffered_cold,
};

const MIB: u64 = 1024 * 1024;
static NEXT_BENCH_ID: AtomicU64 = AtomicU64::new(1);

fn next_bench_id(tag: &str) -> String {
    let seq = NEXT_BENCH_ID.fetch_add(1, Ordering::Relaxed);
    format!("bench_{tag}_{:x}_{:x}", Utc::now().timestamp_micros(), seq)
}

pub struct BenchmarkEngine;

impl BenchmarkEngine {
    pub fn new() -> Self {
        Self
    }

    pub fn history(
        &self,
        storage: &Storage,
        game_id: Option<&str>,
        limit: usize,
    ) -> Result<Vec<BenchmarkRun>> {
        storage.list_benchmarks(game_id, limit.clamp(1, 200))
    }

    /// Runs a real, reproducible Cold Unbuffered (`FILE_FLAG_NO_BUFFERING`) vs Warm Cached
    /// (`FILE_FLAG_SEQUENTIAL_SCAN` from Windows Standby List) microbenchmark on the game's
    /// highest-priority valid files, capped conservatively by `max_mb` and live RAM budget.
    pub fn run_storage_microbenchmark(
        &self,
        storage: &Storage,
        monitor: &SystemMonitor,
        game: &GameEntry,
        profile_files: &[ProfileFileEntry],
        physical_disk_number: Option<u32>,
        settings: &AppSettings,
        max_mb: u64,
        cancel: &AtomicBool,
    ) -> Result<StorageBenchmarkComparison> {
        let mem_start = monitor.sample_memory(settings)?;
        let requested_bytes = max_mb.clamp(4, 128).saturating_mul(MIB);
        let safe_cap = if mem_start.recommended_preload_budget_bytes > 0 {
            requested_bytes.min(mem_start.recommended_preload_budget_bytes)
        } else {
            // Allow small 16 MiB diagnostic test even under tighter headroom without risking OOM.
            requested_bytes.min(16 * MIB)
        };

        // Select existing valid files up to safe_cap
        let mut targets: Vec<(String, u64)> = Vec::new();
        let mut planned_bytes = 0u64;
        for f in profile_files.iter().filter(|f| f.is_valid) {
            if planned_bytes >= safe_cap {
                break;
            }
            let p = Path::new(&f.file_path);
            let Ok(meta) = std::fs::metadata(p) else {
                continue;
            };
            if !meta.is_file() || meta.len() < 4096 {
                continue;
            }
            let remaining = safe_cap.saturating_sub(planned_bytes);
            // Align per-file cap down to 4096 bytes for clean FILE_FLAG_NO_BUFFERING comparison
            let usable = meta.len().min(remaining) & !4095;
            if usable == 0 {
                continue;
            }
            planned_bytes = planned_bytes.saturating_add(usable);
            targets.push((f.file_path.clone(), usable));
        }

        if targets.is_empty() {
            return Err(HgaError::Validation(
                "No valid files (>= 4 KiB) available in game profile to benchmark".into(),
            ));
        }

        let chunk_bytes = (settings.read_chunk_kb as usize).clamp(128, 2048) * 1024;

        // --- 1. COLD UNBUFFERED PASS (Bypasses OS file cache, reads directly from storage) ---
        let cold_ram_before = monitor.sample_memory(settings)?.avail_phys_bytes / MIB;
        let _ = monitor.sample_disks(settings); // prime PDH delta
        let cold_start = Instant::now();
        let mut cold_bytes = 0u64;
        let mut cold_peak_disk = 0.0f64;
        let mut cold_lat_sum = 0.0f64;
        let mut cold_samples = 0u32;

        for (path, len) in &targets {
            let read = read_file_unbuffered_cold(Path::new(path), Some(*len), chunk_bytes, cancel)?;
            cold_bytes = cold_bytes.saturating_add(read);
            let (util, lat) = sample_target_disk(monitor, settings, physical_disk_number);
            cold_peak_disk = cold_peak_disk.max(util);
            cold_lat_sum += lat;
            cold_samples += 1;
        }

        let cold_elapsed = cold_start.elapsed();
        let cold_ms = cold_elapsed.as_millis().max(1) as u64;
        let cold_mbps = (cold_bytes as f64 / MIB as f64) / cold_elapsed.as_secs_f64().max(0.0005);
        let cold_ram_after = monitor.sample_memory(settings)?.avail_phys_bytes / MIB;

        let cold_run = BenchmarkRun {
            id: next_bench_id("cold"),
            game_id: game.id.clone(),
            game_name: game.name.clone(),
            mode: BenchmarkMode::StorageMicro,
            cache_condition: CacheCondition::ColdUnbuffered,
            duration_ms: cold_ms,
            bytes_read: cold_bytes,
            throughput_mbps: round1(cold_mbps),
            peak_disk_util_pct: round1(cold_peak_disk),
            avg_read_latency_ms: round2(if cold_samples > 0 {
                cold_lat_sum / cold_samples as f64
            } else {
                0.0
            }),
            avail_ram_before_mb: cold_ram_before,
            avail_ram_after_mb: cold_ram_after,
            files_tested: targets.len(),
            notes: "Direct unbuffered read (FILE_FLAG_NO_BUFFERING) bypassing Windows file cache"
                .into(),
            created_at: Utc::now().to_rfc3339(),
        };

        // --- 2. WARM STANDBY LIST PASS (Populate Windows cache, then measure warm cached read) ---
        for (path, len) in &targets {
            let _ = read_file_sequential_cached(
                Path::new(path),
                0,
                Some(*len),
                chunk_bytes,
                cancel,
                |_| Ok(()),
            )?;
        }

        let warm_ram_before = monitor.sample_memory(settings)?.avail_phys_bytes / MIB;
        let _ = monitor.sample_disks(settings);
        let warm_start = Instant::now();
        let mut warm_bytes = 0u64;
        let mut warm_peak_disk = 0.0f64;
        let mut warm_lat_sum = 0.0f64;
        let mut warm_samples = 0u32;

        for (path, len) in &targets {
            let read = read_file_sequential_cached(
                Path::new(path),
                0,
                Some(*len),
                chunk_bytes,
                cancel,
                |_| Ok(()),
            )?;
            warm_bytes = warm_bytes.saturating_add(read);
            let (util, lat) = sample_target_disk(monitor, settings, physical_disk_number);
            warm_peak_disk = warm_peak_disk.max(util);
            warm_lat_sum += lat;
            warm_samples += 1;
        }

        let warm_elapsed = warm_start.elapsed();
        let warm_ms = warm_elapsed.as_millis().max(1) as u64;
        let warm_mbps = (warm_bytes as f64 / MIB as f64) / warm_elapsed.as_secs_f64().max(0.0005);
        let warm_ram_after = monitor.sample_memory(settings)?.avail_phys_bytes / MIB;

        let warm_run = BenchmarkRun {
            id: next_bench_id("warm"),
            game_id: game.id.clone(),
            game_name: game.name.clone(),
            mode: BenchmarkMode::StorageMicro,
            cache_condition: CacheCondition::WarmPreloaded,
            duration_ms: warm_ms,
            bytes_read: warm_bytes,
            throughput_mbps: round1(warm_mbps),
            peak_disk_util_pct: round1(warm_peak_disk),
            avg_read_latency_ms: round2(if warm_samples > 0 {
                warm_lat_sum / warm_samples as f64
            } else {
                0.0
            }),
            avail_ram_before_mb: warm_ram_before,
            avail_ram_after_mb: warm_ram_after,
            files_tested: targets.len(),
            notes: "Buffered sequential read served from Windows System File Cache / Standby List"
                .into(),
            created_at: Utc::now().to_rfc3339(),
        };

        storage.insert_benchmark(&cold_run)?;
        storage.insert_benchmark(&warm_run)?;

        let speedup_ratio = round2(cold_elapsed.as_secs_f64() / warm_elapsed.as_secs_f64().max(0.0001));
        let time_saved_ms = (cold_ms as i64) - (warm_ms as i64);

        Ok(StorageBenchmarkComparison {
            cold: cold_run,
            warm: warm_run,
            speedup_ratio,
            time_saved_ms,
        })
    }

    /// Observes a real launched game process during its startup window, recording
    /// actual process I/O bytes, peak disk utilization, duration, and memory delta.
    pub fn observe_launch_telemetry(
        &self,
        storage: &Storage,
        monitor: &SystemMonitor,
        game: &GameEntry,
        pid: u32,
        physical_disk_number: Option<u32>,
        settings: &AppSettings,
        observe_secs: u64,
        cache_condition: CacheCondition,
    ) -> Result<BenchmarkRun> {
        let ram_before = monitor.sample_memory(settings)?.avail_phys_bytes / MIB;
        let _ = monitor.sample_disks(settings);
        let max_duration = Duration::from_secs(observe_secs.clamp(2, 60));
        let start = Instant::now();

        let mut max_read_bytes = 0u64;
        let mut max_read_ops = 0u64;
        let mut peak_disk_util = 0.0f64;
        let mut lat_sum = 0.0f64;
        let mut samples = 0u32;

        while start.elapsed() < max_duration {
            if let Some(tel) = query_process_telemetry(pid) {
                max_read_bytes = max_read_bytes.max(tel.read_bytes);
                max_read_ops = max_read_ops.max(tel.read_ops);
            }
            let (util, lat) = sample_target_disk(monitor, settings, physical_disk_number);
            peak_disk_util = peak_disk_util.max(util);
            lat_sum += lat;
            samples += 1;

            if !is_process_alive(pid) {
                break;
            }
            std::thread::sleep(Duration::from_millis(250));
        }

        let elapsed = start.elapsed();
        let duration_ms = elapsed.as_millis().max(1) as u64;
        let mbps = (max_read_bytes as f64 / MIB as f64) / elapsed.as_secs_f64().max(0.001);
        let ram_after = monitor.sample_memory(settings)?.avail_phys_bytes / MIB;

        let run = BenchmarkRun {
            id: next_bench_id("launch"),
            game_id: game.id.clone(),
            game_name: game.name.clone(),
            mode: BenchmarkMode::GameLaunch,
            cache_condition,
            duration_ms,
            bytes_read: max_read_bytes,
            throughput_mbps: round1(mbps),
            peak_disk_util_pct: round1(peak_disk_util),
            avg_read_latency_ms: round2(if samples > 0 {
                lat_sum / samples as f64
            } else {
                0.0
            }),
            avail_ram_before_mb: ram_before,
            avail_ram_after_mb: ram_after,
            files_tested: max_read_ops as usize,
            notes: format!(
                "Observed PID {pid} startup window ({:.1}s, {max_read_ops} read ops)",
                elapsed.as_secs_f64()
            ),
            created_at: Utc::now().to_rfc3339(),
        };

        storage.insert_benchmark(&run)?;
        Ok(run)
    }
}

impl Default for BenchmarkEngine {
    fn default() -> Self {
        Self::new()
    }
}

fn sample_target_disk(
    monitor: &SystemMonitor,
    settings: &AppSettings,
    physical_disk_number: Option<u32>,
) -> (f64, f64) {
    let (total, disks) = monitor.sample_disks(settings);
    let target = physical_disk_number
        .and_then(|num| disks.iter().find(|d| d.physical_disk_number == Some(num)))
        .unwrap_or(&total);
    (target.disk_time_pct, target.avg_read_ms)
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}
