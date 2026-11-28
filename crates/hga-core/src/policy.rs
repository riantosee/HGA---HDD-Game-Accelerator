use crate::models::{AppSettings, DiskBusyState, MemoryPressure, OptimizationMode};

const MIB: u64 = 1024 * 1024;

/// Computes a conservative preload RAM budget in bytes.
///
/// Design principles:
/// - Never lock RAM or push the system into memory pressure.
/// - Always preserve `min_free_ram_mb` untouched for Windows & foreground apps.
/// - Hard-cap by optimization mode percentage of total physical RAM to prevent Standby List churn.
pub fn calculate_preload_budget(
    avail_phys_bytes: u64,
    total_phys_bytes: u64,
    memory_load_pct: u32,
    settings: &AppSettings,
) -> u64 {
    if memory_load_pct >= settings.pause_memory_load_pct {
        return 0;
    }

    let headroom_bytes = settings.min_free_ram_mb.saturating_mul(MIB);
    if avail_phys_bytes <= headroom_bytes {
        return 0;
    }

    let usable_avail = avail_phys_bytes - headroom_bytes;
    let mode_total_cap_pct: u64 = match settings.optimization_mode {
        OptimizationMode::Conservative => 15,
        OptimizationMode::Balanced => 25,
        OptimizationMode::Aggressive => 35,
    };

    let mode_avail_pct: u64 = match settings.optimization_mode {
        OptimizationMode::Conservative => settings.max_ram_budget_pct.min(30) as u64,
        OptimizationMode::Balanced => settings.max_ram_budget_pct.min(50) as u64,
        OptimizationMode::Aggressive => settings.max_ram_budget_pct.min(65) as u64,
    };

    let from_avail = usable_avail.saturating_mul(mode_avail_pct) / 100;
    let from_total = total_phys_bytes.saturating_mul(mode_total_cap_pct) / 100;

    from_avail.min(from_total)
}

pub fn classify_memory_pressure(
    memory_load_pct: u32,
    avail_phys_bytes: u64,
    settings: &AppSettings,
) -> MemoryPressure {
    let headroom_bytes = settings.min_free_ram_mb.saturating_mul(MIB);
    if memory_load_pct >= settings.pause_memory_load_pct || avail_phys_bytes <= headroom_bytes {
        MemoryPressure::Critical
    } else if memory_load_pct >= settings.pause_memory_load_pct.saturating_sub(10)
        || avail_phys_bytes <= headroom_bytes.saturating_mul(3) / 2
    {
        MemoryPressure::Elevated
    } else {
        MemoryPressure::Normal
    }
}

pub fn classify_disk_busy(
    disk_time_pct: f64,
    queue_length: f64,
    settings: &AppSettings,
) -> DiskBusyState {
    if disk_time_pct >= settings.pause_disk_util_pct || queue_length >= 3.0 {
        DiskBusyState::Busy
    } else if disk_time_pct >= settings.pause_disk_util_pct * 0.5 || queue_length >= 1.2 {
        DiskBusyState::Moderate
    } else {
        DiskBusyState::Idle
    }
}

/// Validates and clamps user settings to safe operational boundaries.
pub fn sanitize_settings(mut s: AppSettings) -> AppSettings {
    s.max_ram_budget_pct = s.max_ram_budget_pct.clamp(10, 65);
    s.min_free_ram_mb = s.min_free_ram_mb.clamp(1024, 16384);
    s.pause_memory_load_pct = s.pause_memory_load_pct.clamp(60, 90);
    s.pause_disk_util_pct = s.pause_disk_util_pct.clamp(30.0, 95.0);
    s.max_preload_concurrency = s.max_preload_concurrency.clamp(1, 2);
    s.read_chunk_kb = s.read_chunk_kb.clamp(128, 2048);
    s.telemetry_interval_ms = s.telemetry_interval_ms.clamp(500, 10000);
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1024 * 1024 * 1024;

    #[test]
    fn budget_drops_to_zero_under_high_memory_load() {
        let settings = AppSettings::default();
        let budget = calculate_preload_budget(4 * GIB, 12 * GIB, 80, &settings);
        assert_eq!(budget, 0);
    }

    #[test]
    fn budget_drops_to_zero_when_below_headroom() {
        let settings = AppSettings::default();
        let budget = calculate_preload_budget(1 * GIB, 12 * GIB, 75, &settings);
        assert_eq!(budget, 0);
    }

    #[test]
    fn budget_is_conservative_on_12gb_system_with_3_5gb_free() {
        let settings = AppSettings::default();
        // 3.5 GiB free, 1.5 GiB headroom => 2.0 GiB usable, 40% => ~819 MiB
        let budget = calculate_preload_budget((3584) * MIB, 12 * GIB, 70, &settings);
        assert_eq!(budget, 819 * MIB + (2048 * MIB * 40 / 100 - 819 * MIB));
        assert!(budget > 700 * MIB && budget < 900 * MIB);
    }

    #[test]
    fn budget_is_capped_by_total_ram_ratio_on_32gb_system() {
        let settings = AppSettings::default();
        // 28 GiB free on 32 GiB => 40% of 26.5 GiB = 10.6 GiB, capped at 25% of 32 GiB = 8 GiB
        let budget = calculate_preload_budget(28 * GIB, 32 * GIB, 12, &settings);
        assert_eq!(budget, 8 * GIB);
    }

    #[test]
    fn classifies_memory_pressure_correctly() {
        let settings = AppSettings::default();
        assert_eq!(
            classify_memory_pressure(82, 4 * GIB, &settings),
            MemoryPressure::Critical
        );
        assert_eq!(
            classify_memory_pressure(72, 4 * GIB, &settings),
            MemoryPressure::Elevated
        );
        assert_eq!(
            classify_memory_pressure(55, 6 * GIB, &settings),
            MemoryPressure::Normal
        );
    }

    #[test]
    fn classifies_disk_busy_states() {
        let settings = AppSettings::default();
        assert_eq!(classify_disk_busy(5.0, 0.0, &settings), DiskBusyState::Idle);
        assert_eq!(
            classify_disk_busy(40.0, 0.5, &settings),
            DiskBusyState::Moderate
        );
        assert_eq!(classify_disk_busy(75.0, 1.0, &settings), DiskBusyState::Busy);
        assert_eq!(classify_disk_busy(20.0, 3.5, &settings), DiskBusyState::Busy);
    }

    #[test]
    fn sanitizes_extreme_settings() {
        let mut s = AppSettings::default();
        s.max_ram_budget_pct = 99;
        s.min_free_ram_mb = 64;
        s.max_preload_concurrency = 32;
        let clean = sanitize_settings(s);
        assert_eq!(clean.max_ram_budget_pct, 65);
        assert_eq!(clean.min_free_ram_mb, 1024);
        assert_eq!(clean.max_preload_concurrency, 2);
    }
}
