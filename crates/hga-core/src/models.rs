use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Hdd,
    Ssd,
    Unknown,
}

impl MediaKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            MediaKind::Hdd => "hdd",
            MediaKind::Ssd => "ssd",
            MediaKind::Unknown => "unknown",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "hdd" => MediaKind::Hdd,
            "ssd" => MediaKind::Ssd,
            _ => MediaKind::Unknown,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriveInfo {
    pub drive_letter: String,
    pub volume_label: String,
    pub filesystem: String,
    pub physical_disk_number: Option<u32>,
    pub model: String,
    pub bus_type: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub incurs_seek_penalty: Option<bool>,
    pub trim_enabled: Option<bool>,
    pub detected_media: MediaKind,
    pub override_media: Option<MediaKind>,
    pub effective_media: MediaKind,
    pub detection_notes: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryPressure {
    Normal,
    Elevated,
    Critical,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemorySnapshot {
    pub total_phys_bytes: u64,
    pub avail_phys_bytes: u64,
    pub used_phys_bytes: u64,
    pub memory_load_pct: u32,
    pub pressure: MemoryPressure,
    pub recommended_preload_budget_bytes: u64,
    pub timestamp_unix_ms: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiskBusyState {
    Idle,
    Moderate,
    Busy,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskMetrics {
    pub instance_name: String,
    pub physical_disk_number: Option<u32>,
    pub disk_time_pct: f64,
    pub current_queue_length: f64,
    pub read_bytes_per_sec: f64,
    pub write_bytes_per_sec: f64,
    pub avg_read_ms: f64,
    pub busy_state: DiskBusyState,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemSnapshot {
    pub memory: MemorySnapshot,
    pub total_disk: DiskMetrics,
    pub disks: Vec<DiskMetrics>,
    pub drives: Vec<DriveInfo>,
    pub is_elevated: bool,
    pub timestamp_unix_ms: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OptimizationMode {
    Conservative,
    Balanced,
    Aggressive,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub optimization_mode: OptimizationMode,
    /// Maximum percentage of headroom-adjusted available RAM to budget for Standby preloading.
    pub max_ram_budget_pct: u32,
    /// Minimum physical RAM (MiB) that must remain untouched as OS headroom.
    pub min_free_ram_mb: u64,
    /// Memory load percentage at or above which preloading pauses immediately.
    pub pause_memory_load_pct: u32,
    /// Physical disk % busy threshold at or above which preloading throttles/pauses.
    pub pause_disk_util_pct: f64,
    /// Maximum concurrent preload file streams per physical HDD (1 recommended for HDD).
    pub max_preload_concurrency: u32,
    /// Sequential read buffer chunk size in KiB (e.g. 512 KiB).
    pub read_chunk_kb: u32,
    /// Automatically cancel startup preloading when any registered game starts.
    pub auto_stop_on_game_launch: bool,
    /// UI telemetry refresh interval in milliseconds (higher = lower CPU/RAM overhead).
    pub telemetry_interval_ms: u64,
    /// Allow ETW kernel file profiling when the app is explicitly launched elevated.
    pub enable_etw_when_elevated: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            optimization_mode: OptimizationMode::Balanced,
            max_ram_budget_pct: 40,
            min_free_ram_mb: 1536,
            pause_memory_load_pct: 80,
            pause_disk_util_pct: 70.0,
            max_preload_concurrency: 1,
            read_chunk_kb: 512,
            auto_stop_on_game_launch: true,
            telemetry_interval_ms: 1500,
            enable_etw_when_elevated: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameEntry {
    pub id: String,
    pub name: String,
    pub exe_path: String,
    pub install_dir: String,
    pub drive_letter: String,
    pub effective_media: MediaKind,
    pub launch_args: String,
    pub enabled: bool,
    pub last_played_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisterGameRequest {
    pub name: String,
    pub exe_path: String,
    pub install_dir: Option<String>,
    pub launch_args: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameSource {
    Steam,
    Epic,
    Folder,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedGame {
    pub name: String,
    pub exe_path: String,
    pub install_dir: String,
    pub drive_letter: String,
    pub effective_media: MediaKind,
    pub source: GameSource,
    pub steam_app_id: Option<String>,
    pub already_registered: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunningGameState {
    pub game_id: String,
    pub game_name: String,
    pub pid: u32,
    pub exe_name: String,
    pub started_at_ms: i64,
    pub read_bytes: u64,
    pub read_ops: u64,
    pub write_bytes: u64,
    pub working_set_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileSourceTier {
    Heuristic,
    ProcessIo,
    EtwKernel,
}

impl ProfileSourceTier {
    pub fn as_str(&self) -> &'static str {
        match self {
            ProfileSourceTier::Heuristic => "heuristic",
            ProfileSourceTier::ProcessIo => "process_io",
            ProfileSourceTier::EtwKernel => "etw_kernel",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s {
            "process_io" => ProfileSourceTier::ProcessIo,
            "etw_kernel" => ProfileSourceTier::EtwKernel,
            _ => ProfileSourceTier::Heuristic,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileFileEntry {
    pub id: i64,
    pub game_id: String,
    pub file_path: String,
    pub file_size: u64,
    pub mtime_unix: i64,
    pub access_count: u32,
    pub startup_score: f64,
    pub etw_offset_bytes: Option<u64>,
    pub etw_read_bytes: Option<u64>,
    pub is_valid: bool,
    pub last_seen_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameProfileSummary {
    pub game_id: String,
    pub source_tier: ProfileSourceTier,
    pub total_files: usize,
    pub valid_files: usize,
    pub total_bytes: u64,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RevalidationReport {
    pub checked: usize,
    pub valid: usize,
    pub updated: usize,
    pub invalidated: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameProfileDetail {
    pub summary: GameProfileSummary,
    pub files: Vec<ProfileFileEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreloadStatus {
    Idle,
    Planning,
    Running,
    Throttled,
    PausedMemory,
    PausedDisk,
    Completed,
    Cancelled,
    AbortedGameStarted,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreloadProgress {
    pub job_id: Option<String>,
    pub game_id: Option<String>,
    pub game_name: Option<String>,
    pub status: PreloadStatus,
    pub files_total: usize,
    pub files_completed: usize,
    pub files_skipped_fresh: usize,
    pub bytes_budget: u64,
    pub bytes_planned: u64,
    pub bytes_read: u64,
    pub current_file: Option<String>,
    pub throughput_mbps: f64,
    pub started_at_ms: Option<i64>,
    pub updated_at_ms: i64,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreloadCandidate {
    pub file_path: String,
    pub file_size: u64,
    pub mtime_unix: i64,
    pub score: f64,
    pub offset_bytes: u64,
    pub bytes_to_read: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreloadPlan {
    pub game_id: String,
    pub game_name: String,
    pub budget_bytes: u64,
    pub planned_bytes: u64,
    pub skipped_fresh_files: usize,
    pub memory_pressure: MemoryPressure,
    pub candidates: Vec<PreloadCandidate>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BenchmarkMode {
    StorageMicro,
    GameLaunch,
}

impl BenchmarkMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            BenchmarkMode::StorageMicro => "storage_micro",
            BenchmarkMode::GameLaunch => "game_launch",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s {
            "game_launch" => BenchmarkMode::GameLaunch,
            _ => BenchmarkMode::StorageMicro,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CacheCondition {
    ColdUnbuffered,
    WarmPreloaded,
    ColdPostReboot,
    StandardRun,
}

impl CacheCondition {
    pub fn as_str(&self) -> &'static str {
        match self {
            CacheCondition::ColdUnbuffered => "cold_unbuffered",
            CacheCondition::WarmPreloaded => "warm_preloaded",
            CacheCondition::ColdPostReboot => "cold_post_reboot",
            CacheCondition::StandardRun => "standard_run",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s {
            "cold_unbuffered" => CacheCondition::ColdUnbuffered,
            "warm_preloaded" => CacheCondition::WarmPreloaded,
            "cold_post_reboot" => CacheCondition::ColdPostReboot,
            _ => CacheCondition::StandardRun,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkRun {
    pub id: String,
    pub game_id: String,
    pub game_name: String,
    pub mode: BenchmarkMode,
    pub cache_condition: CacheCondition,
    pub duration_ms: u64,
    pub bytes_read: u64,
    pub throughput_mbps: f64,
    pub peak_disk_util_pct: f64,
    pub avg_read_latency_ms: f64,
    pub avail_ram_before_mb: u64,
    pub avail_ram_after_mb: u64,
    pub files_tested: usize,
    pub notes: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageBenchmarkComparison {
    pub cold: BenchmarkRun,
    pub warm: BenchmarkRun,
    pub speedup_ratio: f64,
    pub time_saved_ms: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

impl LogLevel {
    pub fn as_str(&self) -> &'static str {
        match self {
            LogLevel::Debug => "debug",
            LogLevel::Info => "info",
            LogLevel::Warn => "warn",
            LogLevel::Error => "error",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s {
            "debug" => LogLevel::Debug,
            "warn" => LogLevel::Warn,
            "error" => LogLevel::Error,
            _ => LogLevel::Info,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivityLogEntry {
    pub id: i64,
    pub timestamp: String,
    pub level: LogLevel,
    pub module: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineHealth {
    pub version: String,
    pub is_elevated: bool,
    pub db_path: String,
    pub hdd_count: usize,
    pub registered_games: usize,
    pub scheduler_status: PreloadStatus,
    pub uptime_secs: u64,
}
