use std::collections::HashMap;
use std::sync::Mutex;

use chrono::Utc;
use hga_core::{
    calculate_preload_budget, classify_disk_busy, classify_memory_pressure, AppSettings,
    DiskMetrics, DriveInfo, MediaKind, MemorySnapshot, Result, SystemSnapshot,
};
use hga_windows::{enumerate_fixed_drives, is_process_elevated, query_memory_status, DiskPdhMonitor};

pub struct SystemMonitor {
    pdh: Mutex<Option<DiskPdhMonitor>>,
}

impl SystemMonitor {
    pub fn new() -> Self {
        let pdh = match DiskPdhMonitor::new() {
            Ok(mon) => Some(mon),
            Err(err) => {
                tracing::warn!("PDH disk monitor unavailable: {err}");
                None
            }
        };
        Self {
            pdh: Mutex::new(pdh),
        }
    }

    pub fn sample_memory(&self, settings: &AppSettings) -> Result<MemorySnapshot> {
        let raw = query_memory_status()?;
        let used_phys_bytes = raw.total_phys_bytes.saturating_sub(raw.avail_phys_bytes);
        let pressure =
            classify_memory_pressure(raw.memory_load_pct, raw.avail_phys_bytes, settings);
        let budget = calculate_preload_budget(
            raw.avail_phys_bytes,
            raw.total_phys_bytes,
            raw.memory_load_pct,
            settings,
        );
        Ok(MemorySnapshot {
            total_phys_bytes: raw.total_phys_bytes,
            avail_phys_bytes: raw.avail_phys_bytes,
            used_phys_bytes,
            memory_load_pct: raw.memory_load_pct,
            pressure,
            recommended_preload_budget_bytes: budget,
            timestamp_unix_ms: Utc::now().timestamp_millis(),
        })
    }

    pub fn sample_disks(&self, settings: &AppSettings) -> (DiskMetrics, Vec<DiskMetrics>) {
        let mut guard = match self.pdh.lock() {
            Ok(g) => g,
            Err(_) => return fallback_disks(),
        };

        let Some(pdh) = guard.as_mut() else {
            return fallback_disks();
        };

        match pdh.sample() {
            Ok((mut total, mut per_disk)) => {
                total.busy_state = classify_disk_busy(
                    total.disk_time_pct,
                    total.current_queue_length,
                    settings,
                );
                for d in &mut per_disk {
                    d.busy_state =
                        classify_disk_busy(d.disk_time_pct, d.current_queue_length, settings);
                }
                (total, per_disk)
            }
            Err(err) => {
                tracing::warn!("PDH sample failed: {err}");
                fallback_disks()
            }
        }
    }

    pub fn detect_drives(&self, overrides: &HashMap<String, MediaKind>) -> Result<Vec<DriveInfo>> {
        enumerate_fixed_drives(overrides)
    }

    pub fn collect_snapshot(
        &self,
        settings: &AppSettings,
        drive_overrides: &HashMap<String, MediaKind>,
    ) -> Result<SystemSnapshot> {
        let memory = self.sample_memory(settings)?;
        let (total_disk, disks) = self.sample_disks(settings);
        let drives = self.detect_drives(drive_overrides)?;
        Ok(SystemSnapshot {
            memory,
            total_disk,
            disks,
            drives,
            is_elevated: is_process_elevated(),
            timestamp_unix_ms: Utc::now().timestamp_millis(),
        })
    }
}

impl Default for SystemMonitor {
    fn default() -> Self {
        Self::new()
    }
}

fn fallback_disks() -> (DiskMetrics, Vec<DiskMetrics>) {
    (
        DiskMetrics {
            instance_name: "_Total".to_string(),
            physical_disk_number: None,
            disk_time_pct: 0.0,
            current_queue_length: 0.0,
            read_bytes_per_sec: 0.0,
            write_bytes_per_sec: 0.0,
            avg_read_ms: 0.0,
            busy_state: hga_core::DiskBusyState::Idle,
        },
        Vec::new(),
    )
}
