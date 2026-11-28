import { useEffect, useState } from "react";
import { api } from "../api";
import { formatBytes } from "../format";
import type {
  GameEntry,
  PreloadPlan,
  PreloadProgress,
  PreloadStatus,
  SystemSnapshot,
} from "../types";

interface OptimizationViewProps {
  games: GameEntry[];
  initialGameId?: string | null;
  snapshot: SystemSnapshot | null;
  preload: PreloadProgress | null;
  onRefresh: () => Promise<void>;
}

const ACTIVE_STATES: PreloadStatus[] = [
  "planning",
  "running",
  "throttled",
  "paused_disk",
];

const statusBadge: Record<PreloadStatus, string> = {
  idle: "border-border bg-canvas text-slate-400",
  planning: "border-sky-500/30 bg-sky-500/10 text-sky-300",
  running: "border-emerald-500/30 bg-emerald-500/15 text-emerald-300",
  throttled: "border-amber-500/30 bg-amber-500/15 text-amber-300",
  paused_memory: "border-rose-500/30 bg-rose-500/15 text-rose-300",
  paused_disk: "border-amber-500/30 bg-amber-500/15 text-amber-300",
  completed: "border-emerald-500/30 bg-emerald-500/10 text-emerald-300",
  cancelled: "border-slate-600 bg-slate-800 text-slate-300",
  aborted_game_started: "border-sky-500/30 bg-sky-500/10 text-sky-300",
  failed: "border-rose-500/30 bg-rose-500/15 text-rose-300",
};

export function OptimizationView({
  games,
  initialGameId,
  snapshot,
  preload,
  onRefresh,
}: OptimizationViewProps) {
  const defaultGame =
    games.find((g) => g.id === initialGameId) ??
    games.find((g) => g.effective_media === "hdd") ??
    games[0] ??
    null;
  const [selectedId, setSelectedId] = useState<string>(defaultGame?.id ?? "");
  const [plan, setPlan] = useState<PreloadPlan | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (initialGameId && games.some((g) => g.id === initialGameId)) {
      setSelectedId(initialGameId);
      setPlan(null);
    }
  }, [initialGameId, games]);

  useEffect(() => {
    if (!selectedId && defaultGame) {
      setSelectedId(defaultGame.id);
    } else if (selectedId && !games.some((g) => g.id === selectedId)) {
      setSelectedId(defaultGame?.id ?? "");
    }
  }, [games, selectedId, defaultGame]);

  const isRunning = preload ? ACTIVE_STATES.includes(preload.status) : false;
  const pct =
    preload && preload.bytes_planned > 0
      ? Math.min(100, (preload.bytes_read / preload.bytes_planned) * 100)
      : preload?.status === "completed"
        ? 100
        : 0;

  const handlePreview = async () => {
    if (!selectedId) return;
    setBusy(true);
    setError(null);
    try {
      const next = await api.previewPreloadPlan(selectedId);
      setPlan(next);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleStart = async () => {
    if (!selectedId) return;
    setBusy(true);
    setError(null);
    try {
      const nextPlan = await api.previewPreloadPlan(selectedId);
      setPlan(nextPlan);
      await api.startPreload(selectedId);
      await onRefresh();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleCancel = async () => {
    setError(null);
    try {
      await api.cancelPreload();
      await onRefresh();
    } catch (e) {
      setError(String(e));
    }
  };

  const handleResetLedger = async () => {
    setError(null);
    try {
      await api.clearPreloadLedger();
      if (selectedId) {
        const next = await api.previewPreloadPlan(selectedId);
        setPlan(next);
      }
    } catch (e) {
      setError(String(e));
    }
  };

  return (
    <div className="max-w-5xl space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-lg font-semibold tracking-tight text-slate-100">
            Optimization Center
          </h1>
          <p className="text-xs text-slate-400">
            Controlled sequential Windows Standby List preloading with live RAM & disk guardrails
          </p>
        </div>

        {preload && (
          <span
            className={`rounded border px-2.5 py-1 font-mono text-xs uppercase ${
              statusBadge[preload.status]
            }`}
          >
            {preload.status.replace(/_/g, " ")}
          </span>
        )}
      </div>

      {error && (
        <div className="rounded-md border border-rose-500/30 bg-rose-500/10 px-3.5 py-2 text-xs text-rose-300">
          {error}
        </div>
      )}

      {/* Live Guardrails Strip */}
      {snapshot && (
        <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
          <div className="rounded-lg border border-border bg-surface p-3.5">
            <div className="text-[10px] uppercase tracking-wider text-slate-400">
              Available Standby Budget
            </div>
            <div className="mt-1 font-mono text-xl font-semibold text-emerald-400 tabular-nums">
              {formatBytes(snapshot.memory.recommended_preload_budget_bytes)}
            </div>
            <div className="mt-0.5 font-mono text-[11px] text-slate-500">
              Free RAM: {formatBytes(snapshot.memory.avail_phys_bytes)} ({snapshot.memory.memory_load_pct}% load)
            </div>
          </div>

          <div className="rounded-lg border border-border bg-surface p-3.5">
            <div className="text-[10px] uppercase tracking-wider text-slate-400">
              Memory Protection
            </div>
            <div className="mt-1 font-mono text-xl font-semibold capitalize text-slate-100">
              {snapshot.memory.pressure}
            </div>
            <div className="mt-0.5 text-[11px] text-slate-500">
              Auto-stops if RAM reaches critical load
            </div>
          </div>

          <div className="rounded-lg border border-border bg-surface p-3.5">
            <div className="text-[10px] uppercase tracking-wider text-slate-400">
              Disk Scheduler State
            </div>
            <div className="mt-1 font-mono text-xl font-semibold capitalize text-slate-100">
              {snapshot.total_disk.busy_state} ({snapshot.total_disk.disk_time_pct.toFixed(0)}%)
            </div>
            <div className="mt-0.5 font-mono text-[11px] text-slate-500">
              Background I/O priority · auto-stops on game launch
            </div>
          </div>
        </div>
      )}

      {/* Control Panel */}
      {games.length === 0 ? (
        <div className="rounded-lg border border-border bg-surface p-6 text-xs text-slate-400">
          Register at least one game in <strong className="text-slate-200">Game Library</strong>{" "}
          before running Standby List preloading.
        </div>
      ) : (
        <div className="rounded-lg border border-border bg-surface p-4 space-y-4">
          <div className="flex flex-wrap items-end gap-3">
            <label className="min-w-[220px] flex-1 space-y-1">
              <span className="block text-xs text-slate-400">Target Registered Game</span>
              <select
                value={selectedId}
                disabled={isRunning}
                onChange={(e) => {
                  setSelectedId(e.target.value);
                  setPlan(null);
                }}
                className="w-full rounded border border-border bg-canvas px-2.5 py-1.5 text-xs text-slate-100 focus:border-sky-500 focus:outline-none disabled:opacity-50"
              >
                {games.map((g) => (
                  <option key={g.id} value={g.id}>
                    {g.name} ({g.drive_letter}:\ · {g.effective_media.toUpperCase()})
                    {!g.enabled ? " [Disabled]" : ""}
                  </option>
                ))}
              </select>
            </label>

            <button
              disabled={busy || isRunning || !selectedId}
              onClick={() => void handlePreview()}
              className="rounded border border-border bg-canvas px-3 py-1.5 text-xs font-medium text-slate-200 hover:bg-surface-hi disabled:opacity-50"
            >
              Preview Plan
            </button>

            {isRunning ? (
              <button
                onClick={() => void handleCancel()}
                className="rounded bg-rose-500 px-4 py-1.5 text-xs font-semibold text-slate-950 hover:bg-rose-400"
              >
                Cancel Preload
              </button>
            ) : (
              <button
                disabled={busy || !selectedId}
                onClick={() => void handleStart()}
                className="rounded bg-sky-500 px-4 py-1.5 text-xs font-semibold text-slate-950 hover:bg-sky-400 disabled:opacity-50"
              >
                {busy ? "Preparing..." : "Start Preload"}
              </button>
            )}

            <button
              disabled={isRunning}
              onClick={() => void handleResetLedger()}
              title="Clear session freshness ledger to allow re-reading already warmed files"
              className="rounded border border-border bg-canvas px-2.5 py-1.5 text-xs text-slate-400 hover:text-slate-200 disabled:opacity-50"
            >
              Reset Ledger
            </button>
          </div>

          {/* Live Progress Bar */}
          {preload && preload.status !== "idle" && (
            <div className="rounded-md border border-border bg-canvas p-3.5 space-y-2">
              <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
                <span className="font-medium text-slate-200">
                  {preload.game_name ?? "Preload Job"}
                </span>
                <span className="font-mono text-slate-300 tabular-nums">
                  {formatBytes(preload.bytes_read)} / {formatBytes(preload.bytes_planned)} ·{" "}
                  {preload.throughput_mbps.toFixed(1)} MB/s
                </span>
              </div>

              <div className="h-2 w-full overflow-hidden rounded-full bg-surface-hi">
                <div
                  className={`h-full transition-all duration-300 ${
                    preload.status === "paused_memory" || preload.status === "failed"
                      ? "bg-rose-400"
                      : preload.status === "throttled" || preload.status === "paused_disk"
                        ? "bg-amber-400"
                        : "bg-sky-400"
                  }`}
                  style={{ width: `${pct.toFixed(1)}%` }}
                />
              </div>

              <div className="flex flex-wrap items-center justify-between gap-2 font-mono text-[11px] text-slate-500">
                <span>
                  Files: {preload.files_completed}/{preload.files_total}
                  {preload.files_skipped_fresh > 0
                    ? ` (${preload.files_skipped_fresh} fresh skipped)`
                    : ""}
                </span>
                <span className="truncate max-w-md">
                  {preload.current_file ?? preload.reason ?? ""}
                </span>
              </div>
            </div>
          )}
        </div>
      )}

      {/* Candidate Plan Preview Table */}
      {plan && (
        <div className="rounded-lg border border-border bg-surface overflow-hidden">
          <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border px-4 py-3">
            <div>
              <h2 className="text-sm font-medium text-slate-100">
                Preload Candidate Plan — {plan.game_name}
              </h2>
              <p className="font-mono text-[11px] text-slate-400">
                Planned {formatBytes(plan.planned_bytes)} within {formatBytes(plan.budget_bytes)}{" "}
                budget · {plan.candidates.length} files queued
                {plan.skipped_fresh_files > 0
                  ? ` · ${plan.skipped_fresh_files} skipped (already warmed this session)`
                  : ""}
              </p>
            </div>
          </div>

          {plan.candidates.length === 0 ? (
            <div className="p-5 text-center text-xs text-slate-500">
              {plan.budget_bytes === 0
                ? "Preload paused due to memory pressure protection (0 B safe budget)."
                : plan.skipped_fresh_files > 0
                  ? "All candidate files were already preloaded in this session. Click Reset Ledger if you want to warm them again."
                  : "No candidate files available."}
            </div>
          ) : (
            <div className="max-h-72 overflow-y-auto">
              <table className="w-full text-left text-xs">
                <thead className="sticky top-0 bg-surface-hi text-[10px] uppercase tracking-wider text-slate-400">
                  <tr>
                    <th className="px-4 py-2 font-medium">Candidate File</th>
                    <th className="px-3 py-2 font-medium text-right">Score</th>
                    <th className="px-3 py-2 font-medium text-right">Read Window</th>
                    <th className="px-4 py-2 font-medium text-right">File Size</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-border/70 font-mono text-[11px]">
                  {plan.candidates.map((c) => (
                    <tr key={c.file_path} className="hover:bg-surface-hi/40">
                      <td className="max-w-md truncate px-4 py-1.5 text-slate-200" title={c.file_path}>
                        {c.file_path}
                      </td>
                      <td className="px-3 py-1.5 text-right tabular-nums text-sky-300">
                        {(c.score * 100).toFixed(0)}
                      </td>
                      <td className="px-3 py-1.5 text-right tabular-nums text-emerald-400">
                        {formatBytes(c.bytes_to_read)}
                      </td>
                      <td className="px-4 py-1.5 text-right tabular-nums text-slate-400">
                        {formatBytes(c.file_size)}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </div>
      )}
    </div>
  );
}
