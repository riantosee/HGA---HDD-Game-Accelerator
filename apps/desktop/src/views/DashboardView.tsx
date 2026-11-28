import { DriveIcon } from "../components/Icons";
import { Sparkline } from "../components/Sparkline";
import { formatBytes, formatRate } from "../format";
import type {
  DriveInfo,
  EngineHealth,
  GameEntry,
  MediaKind,
  PreloadProgress,
  RunningGameState,
  SystemSnapshot,
} from "../types";

interface DashboardViewProps {
  snapshot: SystemSnapshot | null;
  health: EngineHealth | null;
  preload: PreloadProgress | null;
  games: GameEntry[];
  runningGames: RunningGameState[];
  memHistory: number[];
  diskHistory: number[];
  onOverrideDrive: (driveLetter: string, kind: MediaKind | null) => void;
  onQuickPreload: (gameId: string) => void;
  onOpenLibrary: () => void;
}

const pressureBadge: Record<string, string> = {
  normal: "bg-emerald-500/15 text-emerald-400 border-emerald-500/30",
  elevated: "bg-amber-500/15 text-amber-400 border-amber-500/30",
  critical: "bg-rose-500/15 text-rose-400 border-rose-500/30",
};

const mediaBadge: Record<MediaKind, string> = {
  hdd: "bg-amber-500/15 text-amber-300 border-amber-500/30",
  ssd: "bg-sky-500/15 text-sky-300 border-sky-500/30",
  unknown: "bg-slate-700/40 text-slate-300 border-slate-600/50",
};

export function DashboardView({
  snapshot,
  health,
  preload,
  games,
  runningGames,
  memHistory,
  diskHistory,
  onOverrideDrive,
  onQuickPreload,
  onOpenLibrary,
}: DashboardViewProps) {
  if (!snapshot) {
    return (
      <div className="p-6 text-sm text-slate-400">
        Sampling live Windows memory, PDH disk counters, and storage hardware...
      </div>
    );
  }

  const { memory, total_disk, disks, drives } = snapshot;
  const hddGames = games.filter((g) => g.effective_media === "hdd");
  const budgetPctOfTotal =
    memory.total_phys_bytes > 0
      ? Math.min(100, (memory.recommended_preload_budget_bytes / memory.total_phys_bytes) * 100)
      : 0;

  return (
    <div className="space-y-5">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-lg font-semibold tracking-tight text-slate-100">System Telemetry</h1>
          <p className="text-xs text-slate-400">
            Live Win32 memory status, PDH PhysicalDisk counters, and multi-signal storage detection
          </p>
        </div>
        <div className="flex items-center gap-2 text-xs">
          <span className="rounded border border-border bg-surface px-2.5 py-1 font-mono text-slate-300">
            Scheduler: {(preload?.status ?? "idle").replace(/_/g, " ")}
          </span>
          <span
            className={`rounded border px-2.5 py-1 font-mono ${
              snapshot.is_elevated
                ? "border-emerald-500/30 bg-emerald-500/10 text-emerald-300"
                : "border-border bg-surface text-slate-400"
            }`}
          >
            {snapshot.is_elevated ? "Elevated (ETW Ready)" : "Standard User"}
          </span>
        </div>
      </div>

      {/* Top 4 KPI Cards */}
      <div className="grid grid-cols-1 gap-3.5 sm:grid-cols-2 xl:grid-cols-4">
        {/* Memory */}
        <div className="rounded-lg border border-border border-t-slate-700/50 bg-surface p-4">
          <div className="flex items-center justify-between">
            <span className="text-[11px] font-medium uppercase tracking-wider text-slate-400">
              Physical RAM
            </span>
            <span
              className={`rounded border px-1.5 py-0.5 text-[10px] font-semibold uppercase ${
                pressureBadge[memory.pressure]
              }`}
            >
              {memory.pressure}
            </span>
          </div>
          <div className="mt-2 flex items-baseline gap-2">
            <span className="font-mono text-2xl font-semibold tabular-nums text-slate-100">
              {memory.memory_load_pct}%
            </span>
            <span className="font-mono text-xs text-slate-400">
              {formatBytes(memory.avail_phys_bytes)} free
            </span>
          </div>
          <div className="mt-2">
            <Sparkline values={memHistory} max={100} stroke="#38bdf8" height={30} />
          </div>
          <div className="mt-2 flex h-1.5 w-full overflow-hidden rounded-full bg-canvas">
            <div
              className="bg-sky-500/80 transition-all duration-300 ease-out"
              style={{ width: `${memory.memory_load_pct}%` }}
            />
            <div
              className="bg-emerald-400/75 transition-all duration-300 ease-out"
              style={{ width: `${budgetPctOfTotal.toFixed(1)}%` }}
            />
          </div>
          <div className="mt-1.5 flex justify-between font-mono text-[11px] text-slate-500">
            <span>Used {formatBytes(memory.used_phys_bytes)}</span>
            <span>Total {formatBytes(memory.total_phys_bytes)}</span>
          </div>
        </div>

        {/* Safe Preload Budget */}
        <div className="rounded-lg border border-border border-t-slate-700/50 bg-surface p-4 flex flex-col justify-between">
          <div>
            <div className="flex items-center justify-between">
              <span className="text-[11px] font-medium uppercase tracking-wider text-slate-400">
                Safe Preload Budget
              </span>
              <span className="rounded border border-sky-500/30 bg-sky-500/10 px-1.5 py-0.5 text-[10px] font-medium text-sky-300">
                Standby List
              </span>
            </div>
            <div className="mt-2 font-mono text-2xl font-semibold tabular-nums text-emerald-400">
              {formatBytes(memory.recommended_preload_budget_bytes)}
            </div>
          </div>
          <p className="mt-2 text-xs leading-relaxed text-slate-400">
            Dynamic ceiling from free physical RAM minus OS headroom. Managed safely by Windows
            eviction.
          </p>
        </div>

        {/* Disk Activity */}
        <div className="rounded-lg border border-border border-t-slate-700/50 bg-surface p-4">
          <div className="flex items-center justify-between">
            <span className="text-[11px] font-medium uppercase tracking-wider text-slate-400">
              Disk Activity
            </span>
            <span
              className={`rounded border px-1.5 py-0.5 text-[10px] font-semibold uppercase ${
                total_disk.busy_state === "busy"
                  ? "border-rose-500/30 bg-rose-500/15 text-rose-300"
                  : total_disk.busy_state === "moderate"
                    ? "border-amber-500/30 bg-amber-500/15 text-amber-300"
                    : "border-emerald-500/30 bg-emerald-500/15 text-emerald-300"
              }`}
            >
              {total_disk.busy_state}
            </span>
          </div>
          <div className="mt-2 flex items-baseline gap-2">
            <span className="font-mono text-2xl font-semibold tabular-nums text-slate-100">
              {total_disk.disk_time_pct.toFixed(0)}%
            </span>
            <span className="font-mono text-xs text-slate-400">
              Q={total_disk.current_queue_length.toFixed(1)} · {total_disk.avg_read_ms.toFixed(1)}ms
            </span>
          </div>
          <div className="mt-2">
            <Sparkline values={diskHistory} max={100} stroke="#34d399" height={30} />
          </div>
          <div className="mt-2 flex justify-between font-mono text-[11px] text-slate-500">
            <span>R {formatRate(total_disk.read_bytes_per_sec)}</span>
            <span>W {formatRate(total_disk.write_bytes_per_sec)}</span>
          </div>
        </div>

        {/* Registered Summary */}
        <div className="rounded-lg border border-border border-t-slate-700/50 bg-surface p-4 flex flex-col justify-between">
          <div>
            <span className="text-[11px] font-medium uppercase tracking-wider text-slate-400">
              Acceleration Scope
            </span>
            <div className="mt-2 flex items-baseline gap-4">
              <div>
                <div className="font-mono text-2xl font-semibold tabular-nums text-amber-300">
                  {health?.hdd_count ?? drives.filter((d) => d.effective_media === "hdd").length}
                </div>
                <div className="text-[11px] text-slate-400">HDD Drives</div>
              </div>
              <div className="h-8 w-px bg-border" />
              <div>
                <div className="font-mono text-2xl font-semibold tabular-nums text-slate-100">
                  {games.length}
                </div>
                <div className="text-[11px] text-slate-400">Games ({hddGames.length} HDD)</div>
              </div>
            </div>
          </div>
          <div className="mt-3 flex items-center justify-between text-[11px]">
            <span className="font-mono text-slate-500">
              Running: {runningGames.length}
            </span>
            <button
              onClick={onOpenLibrary}
              className="font-medium text-sky-400 hover:text-sky-300"
            >
              Manage Library →
            </button>
          </div>
        </div>
      </div>

      {/* Quick Preload Strip (only when HDD games exist) */}
      {hddGames.length > 0 && (
        <div className="rounded-lg border border-border bg-surface px-4 py-3 flex flex-wrap items-center justify-between gap-3">
          <div className="text-xs text-slate-300">
            <span className="font-semibold text-amber-300">Quick Warm-Up:</span> Prepare HDD game
            files into Standby List before launching
          </div>
          <div className="flex flex-wrap items-center gap-2">
            {hddGames.slice(0, 4).map((g) => (
              <button
                key={g.id}
                onClick={() => onQuickPreload(g.id)}
                className="rounded border border-sky-500/30 bg-sky-500/10 px-2.5 py-1 text-xs font-medium text-sky-300 hover:bg-sky-500/20"
              >
                Warm {g.name}
              </button>
            ))}
          </div>
        </div>
      )}

      {/* Detected Storage Drives */}
      <div className="rounded-lg border border-border bg-surface overflow-hidden">
        <div className="flex items-center justify-between border-b border-border px-4 py-3">
          <div className="flex items-center gap-2">
            <DriveIcon className="h-4 w-4 text-sky-400" />
            <h2 className="text-sm font-medium text-slate-100">Detected Fixed Drives</h2>
          </div>
          <span className="text-xs text-slate-500">
            Win32 IOCTL Seek-Penalty + TRIM + Bus Inspection
          </span>
        </div>

        <div className="divide-y divide-border">
          {drives.map((drive: DriveInfo) => {
            const diskMetric = disks.find(
              (m) =>
                m.physical_disk_number !== null &&
                m.physical_disk_number === drive.physical_disk_number
            );
            const usedPct =
              drive.total_bytes > 0
                ? ((drive.total_bytes - drive.free_bytes) / drive.total_bytes) * 100
                : 0;

            return (
              <div
                key={drive.drive_letter}
                className="flex flex-col gap-3 px-4 py-3.5 lg:flex-row lg:items-center lg:justify-between hover:bg-surface-hi/35"
              >
                <div className="min-w-0 flex-1 space-y-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="font-mono text-sm font-semibold text-slate-100">
                      {drive.drive_letter}:\
                    </span>
                    {drive.volume_label && (
                      <span className="text-xs font-medium text-slate-300">
                        {drive.volume_label}
                      </span>
                    )}
                    <span
                      className={`rounded border px-1.5 py-0.5 font-mono text-[10px] font-semibold uppercase ${
                        mediaBadge[drive.effective_media]
                      }`}
                    >
                      {drive.effective_media}
                      {drive.override_media ? " (override)" : ""}
                    </span>
                    <span className="font-mono text-[11px] text-slate-500">
                      {drive.bus_type} · {drive.filesystem}
                      {drive.physical_disk_number !== null
                        ? ` · Disk #${drive.physical_disk_number}`
                        : ""}
                    </span>
                  </div>

                  <div className="truncate text-xs text-slate-400">
                    {drive.model} — <span className="text-slate-500">{drive.detection_notes}</span>
                  </div>

                  <div className="flex flex-wrap items-center gap-4 pt-0.5 font-mono text-[11px] text-slate-400">
                    <span>
                      Free {formatBytes(drive.free_bytes)} / {formatBytes(drive.total_bytes)} (
                      {usedPct.toFixed(0)}% used)
                    </span>
                    <span>
                      SeekPenalty:{" "}
                      {drive.incurs_seek_penalty === null
                        ? "N/A"
                        : drive.incurs_seek_penalty
                          ? "Yes"
                          : "No"}
                    </span>
                    <span>
                      TRIM:{" "}
                      {drive.trim_enabled === null
                        ? "N/A"
                        : drive.trim_enabled
                          ? "Enabled"
                          : "Disabled"}
                    </span>
                    {diskMetric && (
                      <span className="text-emerald-400">
                        Active {diskMetric.disk_time_pct.toFixed(0)}% · R{" "}
                        {formatRate(diskMetric.read_bytes_per_sec)}
                      </span>
                    )}
                  </div>
                </div>

                <div className="flex items-center gap-2 shrink-0">
                  <label className="text-[11px] text-slate-500">Media:</label>
                  <select
                    value={drive.override_media ?? "auto"}
                    onChange={(e) => {
                      const v = e.target.value;
                      onOverrideDrive(
                        drive.drive_letter,
                        v === "auto" ? null : (v as MediaKind)
                      );
                    }}
                    className="rounded border border-border bg-canvas px-2 py-1 text-xs text-slate-200 focus:border-sky-500 focus:outline-none"
                  >
                    <option value="auto">Auto ({drive.detected_media.toUpperCase()})</option>
                    <option value="hdd">Force HDD</option>
                    <option value="ssd">Force SSD</option>
                  </select>
                </div>
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}
