import { invoke } from "@tauri-apps/api/core";
import type {
  ActivityLogEntry,
  AppSettings,
  BenchmarkRun,
  CacheCondition,
  DetectedGame,
  DriveInfo,
  EngineHealth,
  GameEntry,
  GameProfileDetail,
  GameProfileSummary,
  MediaKind,
  PreloadPlan,
  PreloadProgress,
  RegisterGameRequest,
  RevalidationReport,
  RunningGameState,
  StorageBenchmarkComparison,
  SystemSnapshot,
} from "./types";

export const api = {
  getEngineHealth: () => invoke<EngineHealth>("get_engine_health"),
  getSystemSnapshot: () => invoke<SystemSnapshot>("get_system_snapshot"),
  getDrives: () => invoke<DriveInfo[]>("get_drives"),
  setDriveOverride: (driveLetter: string, mediaKind: MediaKind | null) =>
    invoke<DriveInfo[]>("set_drive_override", { driveLetter, mediaKind }),
  getSettings: () => invoke<AppSettings>("get_settings"),
  updateSettings: (settings: AppSettings) =>
    invoke<AppSettings>("update_settings", { settings }),
  listGames: () => invoke<GameEntry[]>("list_games"),
  registerGame: (request: RegisterGameRequest) =>
    invoke<GameEntry>("register_game", { request }),
  setGameEnabled: (id: string, enabled: boolean) =>
    invoke<GameEntry>("set_game_enabled", { id, enabled }),
  updateGameLaunchArgs: (id: string, launchArgs: string) =>
    invoke<GameEntry>("update_game_launch_args", { id, launchArgs }),
  removeGame: (id: string) => invoke<void>("remove_game", { id }),
  launchGame: (id: string) => invoke<RunningGameState>("launch_game", { id }),
  listRunningGames: () => invoke<RunningGameState[]>("list_running_games"),
  browseGameExecutable: () => invoke<string | null>("browse_game_executable"),
  browseGamesFolder: () => invoke<string | null>("browse_games_folder"),
  discoverGames: () => invoke<DetectedGame[]>("discover_games"),
  scanGamesFolder: (folderPath: string) =>
    invoke<DetectedGame[]>("scan_games_folder", { folderPath }),
  scanGameProfile: (gameId: string) =>
    invoke<GameProfileSummary>("scan_game_profile", { gameId }),
  revalidateGameProfile: (gameId: string) =>
    invoke<RevalidationReport>("revalidate_game_profile", { gameId }),
  getGameProfile: (gameId: string, limit = 100) =>
    invoke<GameProfileDetail>("get_game_profile", { gameId, limit }),
  runEtwProfile: (gameId: string, durationSecs = 15) =>
    invoke<GameProfileSummary>("run_etw_profile", { gameId, durationSecs }),
  previewPreloadPlan: (gameId: string) =>
    invoke<PreloadPlan>("preview_preload_plan", { gameId }),
  startPreload: (gameId: string) =>
    invoke<PreloadProgress>("start_preload", { gameId }),
  cancelPreload: () => invoke<PreloadProgress>("cancel_preload"),
  clearPreloadLedger: () => invoke<void>("clear_preload_ledger"),
  getPreloadProgress: () => invoke<PreloadProgress>("get_preload_progress"),
  runStorageBenchmark: (gameId: string, maxMb = 32) =>
    invoke<StorageBenchmarkComparison>("run_storage_benchmark", { gameId, maxMb }),
  runLaunchBenchmark: (
    gameId: string,
    observeSecs = 10,
    cacheCondition?: CacheCondition
  ) =>
    invoke<BenchmarkRun>("run_launch_benchmark", {
      gameId,
      observeSecs,
      cacheCondition: cacheCondition ?? null,
    }),
  listBenchmarks: (gameId?: string, limit = 50) =>
    invoke<BenchmarkRun[]>("list_benchmarks", { gameId: gameId ?? null, limit }),
  listLogs: (limit = 150) => invoke<ActivityLogEntry[]>("list_logs", { limit }),
  clearLogs: () => invoke<void>("clear_logs"),
};
