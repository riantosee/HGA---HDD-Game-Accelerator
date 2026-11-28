import { useCallback, useEffect, useState } from "react";
import { api } from "../api";
import { formatBytes, formatTime } from "../format";
import type {
  BenchmarkRun,
  CacheCondition,
  GameEntry,
  StorageBenchmarkComparison,
} from "../types";

interface AnalyticsViewProps {
  games: GameEntry[];
}

const conditionLabel: Record<CacheCondition, { label: string; style: string }> = {
  cold_unbuffered: {
    label: "Cold Unbuffered",
    style: "border-amber-500/30 bg-amber-500/15 text-amber-300",
  },
  warm_preloaded: {
    label: "Warm Standby",
    style: "border-emerald-500/30 bg-emerald-500/15 text-emerald-300",
  },
  cold_post_reboot: {
    label: "Cold Post-Reboot",
    style: "border-amber-500/30 bg-amber-500/10 text-amber-200",
  },
  standard_run: {
    label: "Standard Launch",
    style: "border-sky-500/30 bg-sky-500/10 text-sky-300",
  },
};

export function AnalyticsView({ games }: AnalyticsViewProps) {
  const defaultGame = games.find((g) => g.effective_media === "hdd") ?? games[0] ?? null;
  const [selectedId, setSelectedId] = useState<string>(defaultGame?.id ?? "");
  const [sampleMb, setSampleMb] = useState<number>(32);
  const [history, setHistory] = useState<BenchmarkRun[]>([]);
  const [latest, setLatest] = useState<StorageBenchmarkComparison | null>(null);
  const [running, setRunning] = useState<"micro" | "launch" | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!selectedId && defaultGame) setSelectedId(defaultGame.id);
  }, [defaultGame, selectedId]);

  const loadHistory = useCallback(async () => {
    try {
      const runs = await api.listBenchmarks(undefined, 80);
      setHistory(runs);
    } catch (e) {
      setError(String(e));
    }
  }, []);

  useEffect(() => {
    void loadHistory();
  }, [loadHistory]);

  const handleRunMicro = async () => {
    if (!selectedId) return;
    setRunning("micro");
    setError(null);
    try {
      const cmp = await api.runStorageBenchmark(selectedId, sampleMb);
      setLatest(cmp);
      await loadHistory();
    } catch (e) {
      setError(String(e));
    } finally {
      setRunning(null);
    }
  };

  const handleRunLaunch = async () => {
    if (!selectedId) return;
    setRunning("launch");
    setError(null);
    try {
      await api.runLaunchBenchmark(selectedId, 10);
      await loadHistory();
    } catch (e) {
      setError(String(e));
    } finally {
      setRunning(null);
    }
  };

  const maxThroughput = latest
    ? Math.max(latest.cold.throughput_mbps, latest.warm.throughput_mbps, 1)
    : 1;

  return (
    <div className="max-w-5xl space-y-5">
      <div>
        <h1 className="text-lg font-semibold tracking-tight text-slate-100">
          Performance Analytics
        </h1>
        <p className="text-xs text-slate-400">
          Measured Cold Unbuffered (direct HDD) vs Warm Windows Standby List throughput & launch
          I/O telemetry — zero fabricated FPS claims
        </p>
      </div>

      {error && (
        <div className="rounded-md border border-rose-500/30 bg-rose-500/10 px-3.5 py-2 text-xs text-rose-300">
          {error}
        </div>
      )}

      {/* Benchmark Controls */}
      {games.length === 0 ? (
        <div className="rounded-lg border border-border bg-surface p-6 text-xs text-slate-400">
          Register a game in <strong className="text-slate-200">Game Library</strong> to run Cold
          vs Warm storage benchmarks.
        </div>
      ) : (
        <div className="rounded-lg border border-border bg-surface p-4 flex flex-wrap items-end gap-3">
          <label className="min-w-[200px] flex-1 space-y-1">
            <span className="block text-xs text-slate-400">Target Game</span>
            <select
              value={selectedId}
              disabled={running !== null}
              onChange={(e) => setSelectedId(e.target.value)}
              className="w-full rounded border border-border bg-canvas px-2.5 py-1.5 text-xs text-slate-100 focus:border-sky-500 focus:outline-none disabled:opacity-50"
            >
              {games.map((g) => (
                <option key={g.id} value={g.id}>
                  {g.name} ({g.drive_letter}:\ · {g.effective_media.toUpperCase()})
                </option>
              ))}
            </select>
          </label>

          <label className="space-y-1">
            <span className="block text-xs text-slate-400">Sample Cap</span>
            <select
              value={sampleMb}
              disabled={running !== null}
              onChange={(e) => setSampleMb(Number(e.target.value))}
              className="rounded border border-border bg-canvas px-2.5 py-1.5 font-mono text-xs text-slate-100 focus:border-sky-500 focus:outline-none disabled:opacity-50"
            >
              <option value={16}>16 MiB</option>
              <option value={32}>32 MiB</option>
              <option value={64}>64 MiB</option>
            </select>
          </label>

          <button
            disabled={running !== null || !selectedId}
            onClick={() => void handleRunMicro()}
            className="rounded bg-sky-500 px-3.5 py-1.5 text-xs font-semibold text-slate-950 hover:bg-sky-400 disabled:opacity-50"
          >
            {running === "micro" ? "Benchmarking I/O..." : "Run Cold vs Warm I/O"}
          </button>

          <button
            disabled={running !== null || !selectedId}
            onClick={() => void handleRunLaunch()}
            className="rounded border border-emerald-500/30 bg-emerald-500/15 px-3.5 py-1.5 text-xs font-medium text-emerald-300 hover:bg-emerald-500/25 disabled:opacity-50"
          >
            {running === "launch" ? "Observing Launch (10s)..." : "Measure Launch (10s)"}
          </button>
        </div>
      )}

      {/* Latest Cold vs Warm Comparison */}
      {latest && (
        <div className="rounded-lg border border-emerald-500/30 bg-surface p-4 space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <h2 className="text-sm font-medium text-slate-100">
                Latest Measured Comparison — {latest.cold.game_name}
              </h2>
              <p className="font-mono text-[11px] text-slate-400">
                {latest.cold.files_tested} files · {formatBytes(latest.cold.bytes_read)} tested
              </p>
            </div>
            <div className="text-right font-mono">
              <div className="text-xl font-bold text-emerald-400 tabular-nums">
                {latest.speedup_ratio.toFixed(2)}x
              </div>
              <div className="text-[10px] text-slate-400">
                {latest.time_saved_ms >= 0
                  ? `${latest.time_saved_ms} ms faster (Warm vs Cold)`
                  : `${Math.abs(latest.time_saved_ms)} ms slower`}
              </div>
            </div>
          </div>

          <div className="space-y-2.5 font-mono text-xs">
            <div className="space-y-1">
              <div className="flex justify-between text-slate-300">
                <span>Cold Unbuffered (Direct Disk)</span>
                <span className="tabular-nums text-amber-300">
                  {latest.cold.duration_ms} ms · {latest.cold.throughput_mbps.toFixed(1)} MB/s ·
                  Peak Disk {latest.cold.peak_disk_util_pct.toFixed(0)}%
                </span>
              </div>
              <div className="h-2.5 w-full rounded bg-canvas overflow-hidden">
                <div
                  className="h-full bg-amber-400"
                  style={{
                    width: `${Math.max(4, (latest.cold.throughput_mbps / maxThroughput) * 100)}%`,
                  }}
                />
              </div>
            </div>

            <div className="space-y-1">
              <div className="flex justify-between text-slate-300">
                <span>Warm Preloaded (Windows Standby List)</span>
                <span className="tabular-nums text-emerald-300">
                  {latest.warm.duration_ms} ms · {latest.warm.throughput_mbps.toFixed(1)} MB/s ·
                  RAM Free {latest.warm.avail_ram_after_mb} MiB
                </span>
              </div>
              <div className="h-2.5 w-full rounded bg-canvas overflow-hidden">
                <div
                  className="h-full bg-emerald-400"
                  style={{
                    width: `${Math.max(4, (latest.warm.throughput_mbps / maxThroughput) * 100)}%`,
                  }}
                />
              </div>
            </div>
          </div>
        </div>
      )}

      {/* Benchmark History Table */}
      <div className="rounded-lg border border-border bg-surface overflow-hidden">
        <div className="flex items-center justify-between border-b border-border px-4 py-3">
          <h2 className="text-sm font-medium text-slate-100">Stored Benchmark History</h2>
          <span className="font-mono text-[11px] text-slate-500">{history.length} runs</span>
        </div>

        {history.length === 0 ? (
          <div className="p-6 text-center text-xs text-slate-500">
            No benchmark runs recorded yet.
          </div>
        ) : (
          <div className="max-h-96 overflow-y-auto">
            <table className="w-full text-left text-xs">
              <thead className="sticky top-0 bg-surface-hi text-[10px] uppercase tracking-wider text-slate-400">
                <tr>
                  <th className="px-4 py-2 font-medium">Time</th>
                  <th className="px-3 py-2 font-medium">Game</th>
                  <th className="px-3 py-2 font-medium">Condition</th>
                  <th className="px-3 py-2 font-medium text-right">Duration</th>
                  <th className="px-3 py-2 font-medium text-right">Read</th>
                  <th className="px-3 py-2 font-medium text-right">Throughput</th>
                  <th className="px-3 py-2 font-medium text-right">Peak Disk</th>
                  <th className="px-4 py-2 font-medium text-right">Free RAM</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-border/70 font-mono text-[11px]">
                {history.map((run) => {
                  const badge = conditionLabel[run.cache_condition];
                  return (
                    <tr key={run.id} className="hover:bg-surface-hi/40">
                      <td className="px-4 py-2 text-slate-500 tabular-nums">
                        {formatTime(run.created_at)}
                      </td>
                      <td className="max-w-[150px] truncate px-3 py-2 font-sans text-xs text-slate-200">
                        {run.game_name}
                      </td>
                      <td className="px-3 py-2">
                        <span
                          className={`rounded border px-1.5 py-0.5 text-[10px] ${badge.style}`}
                        >
                          {badge.label}
                        </span>
                      </td>
                      <td className="px-3 py-2 text-right tabular-nums text-slate-200">
                        {run.duration_ms} ms
                      </td>
                      <td className="px-3 py-2 text-right tabular-nums text-slate-400">
                        {formatBytes(run.bytes_read)}
                      </td>
                      <td className="px-3 py-2 text-right tabular-nums text-sky-300">
                        {run.throughput_mbps.toFixed(1)} MB/s
                      </td>
                      <td className="px-3 py-2 text-right tabular-nums text-slate-400">
                        {run.peak_disk_util_pct.toFixed(0)}%
                      </td>
                      <td className="px-4 py-2 text-right tabular-nums text-slate-400">
                        {run.avail_ram_before_mb}→{run.avail_ram_after_mb}M
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}
      </div>
    </div>
  );
}
