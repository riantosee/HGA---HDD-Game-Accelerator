export type MediaKind = "hdd" | "ssd" | "unknown";
export type MemoryPressure = "normal" | "elevated" | "critical";
export type DiskBusyState = "idle" | "moderate" | "busy";
export type OptimizationMode = "conservative" | "balanced" | "aggressive";
export type PreloadStatus =
  | "idle"
  | "planning"
  | "running"
  | "throttled"
  | "paused_memory"
  | "paused_disk"
  | "completed"
  | "cancelled"
  | "aborted_game_started"
  | "failed";
export type LogLevel = "debug" | "info" | "warn" | "error";

export interface DriveInfo {
  drive_letter: string;
  volume_label: string;
  filesystem: string;
  physical_disk_number: number | null;
  model: string;
  bus_type: string;
  total_bytes: number;
  free_bytes: number;
  incurs_seek_penalty: boolean | null;
  trim_enabled: boolean | null;
  detected_media: MediaKind;
  override_media: MediaKind | null;
  effective_media: MediaKind;
  detection_notes: string;
}

export interface MemorySnapshot {
  total_phys_bytes: number;
  avail_phys_bytes: number;
  used_phys_bytes: number;
  memory_load_pct: number;
  pressure: MemoryPressure;
  recommended_preload_budget_bytes: number;
  timestamp_unix_ms: number;
}

export interface DiskMetrics {
  instance_name: string;
  physical_disk_number: number | null;
  disk_time_pct: number;
  current_queue_length: number;
  read_bytes_per_sec: number;
  write_bytes_per_sec: number;
  avg_read_ms: number;
  busy_state: DiskBusyState;
}

export interface SystemSnapshot {
  memory: MemorySnapshot;
  total_disk: DiskMetrics;
  disks: DiskMetrics[];
  drives: DriveInfo[];
  is_elevated: boolean;
  timestamp_unix_ms: number;
}

export interface AppSettings {
  optimization_mode: OptimizationMode;
  max_ram_budget_pct: number;
  min_free_ram_mb: number;
  pause_memory_load_pct: number;
  pause_disk_util_pct: number;
  max_preload_concurrency: number;
  read_chunk_kb: number;
  auto_stop_on_game_launch: boolean;
  telemetry_interval_ms: number;
  enable_etw_when_elevated: boolean;
}

export interface GameEntry {
  id: string;
  name: string;
  exe_path: string;
  install_dir: string;
  drive_letter: string;
  effective_media: MediaKind;
  launch_args: string;
  enabled: boolean;
  last_played_at: string | null;
  created_at: string;
  updated_at: string;
}

export interface RegisterGameRequest {
  name: string;
  exe_path: string;
  install_dir: string | null;
  launch_args: string | null;
}

export type GameSource = "steam" | "epic" | "folder";

export interface DetectedGame {
  name: string;
  exe_path: string;
  install_dir: string;
  drive_letter: string;
  effective_media: MediaKind;
  source: GameSource;
  steam_app_id: string | null;
  already_registered: boolean;
}

export interface RunningGameState {
  game_id: string;
  game_name: string;
  pid: number;
  exe_name: string;
  started_at_ms: number;
  read_bytes: number;
  read_ops: number;
  write_bytes: number;
  working_set_bytes: number;
}

export type ProfileSourceTier = "heuristic" | "process_io" | "etw_kernel";

export interface ProfileFileEntry {
  id: number;
  game_id: string;
  file_path: string;
  file_size: number;
  mtime_unix: number;
  access_count: number;
  startup_score: number;
  etw_offset_bytes: number | null;
  etw_read_bytes: number | null;
  is_valid: boolean;
  last_seen_at: string;
}

export interface GameProfileSummary {
  game_id: string;
  source_tier: ProfileSourceTier;
  total_files: number;
  valid_files: number;
  total_bytes: number;
  updated_at: string | null;
}

export interface RevalidationReport {
  checked: number;
  valid: number;
  updated: number;
  invalidated: number;
}

export interface GameProfileDetail {
  summary: GameProfileSummary;
  files: ProfileFileEntry[];
}

export interface PreloadProgress {
  job_id: string | null;
  game_id: string | null;
  game_name: string | null;
  status: PreloadStatus;
  files_total: number;
  files_completed: number;
  files_skipped_fresh: number;
  bytes_budget: number;
  bytes_planned: number;
  bytes_read: number;
  current_file: string | null;
  throughput_mbps: number;
  started_at_ms: number | null;
  updated_at_ms: number;
  reason: string | null;
}

export interface PreloadCandidate {
  file_path: string;
  file_size: number;
  mtime_unix: number;
  score: number;
  offset_bytes: number;
  bytes_to_read: number;
}

export interface PreloadPlan {
  game_id: string;
  game_name: string;
  budget_bytes: number;
  planned_bytes: number;
  skipped_fresh_files: number;
  memory_pressure: MemoryPressure;
  candidates: PreloadCandidate[];
}

export type CacheCondition =
  | "cold_unbuffered"
  | "warm_preloaded"
  | "cold_post_reboot"
  | "standard_run";

export interface BenchmarkRun {
  id: string;
  game_id: string;
  game_name: string;
  mode: "storage_micro" | "game_launch";
  cache_condition: CacheCondition;
  duration_ms: number;
  bytes_read: number;
  throughput_mbps: number;
  peak_disk_util_pct: number;
  avg_read_latency_ms: number;
  avail_ram_before_mb: number;
  avail_ram_after_mb: number;
  files_tested: number;
  notes: string;
  created_at: string;
}

export interface StorageBenchmarkComparison {
  cold: BenchmarkRun;
  warm: BenchmarkRun;
  speedup_ratio: number;
  time_saved_ms: number;
}

export interface ActivityLogEntry {
  id: number;
  timestamp: string;
  level: LogLevel;
  module: string;
  message: string;
}

export interface EngineHealth {
  version: string;
  is_elevated: boolean;
  db_path: string;
  hdd_count: number;
  registered_games: number;
  scheduler_status: PreloadStatus;
  uptime_secs: number;
}
