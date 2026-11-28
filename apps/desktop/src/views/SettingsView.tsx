import { useEffect, useState } from "react";
import type { AppSettings, EngineHealth, OptimizationMode } from "../types";

interface SettingsViewProps {
  settings: AppSettings | null;
  health: EngineHealth | null;
  onSave: (next: AppSettings) => Promise<void>;
}

export function SettingsView({ settings, health, onSave }: SettingsViewProps) {
  const [draft, setDraft] = useState<AppSettings | null>(settings);
  const [saving, setSaving] = useState(false);
  const [savedNotice, setSavedNotice] = useState(false);

  useEffect(() => {
    setDraft(settings);
  }, [settings]);

  if (!draft) {
    return <div className="p-6 text-sm text-slate-400">Loading settings...</div>;
  }

  const handleSave = async () => {
    setSaving(true);
    setSavedNotice(false);
    try {
      await onSave(draft);
      setSavedNotice(true);
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="max-w-3xl space-y-5">
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-lg font-semibold tracking-tight text-slate-100">Settings</h1>
          <p className="text-xs text-slate-400">
            Conservative resource guardrails & telemetry cadence (persisted to SQLite)
          </p>
        </div>
        <div className="flex items-center gap-3">
          {savedNotice && <span className="text-xs text-emerald-400">Saved</span>}
          <button
            onClick={handleSave}
            disabled={saving}
            className="rounded-md bg-sky-500 px-4 py-1.5 text-xs font-semibold text-slate-950 hover:bg-sky-400 disabled:opacity-50"
          >
            {saving ? "Saving..." : "Save Changes"}
          </button>
        </div>
      </div>

      {/* Optimization Policy */}
      <div className="rounded-lg border border-border bg-surface p-4 space-y-4">
        <h2 className="text-sm font-medium text-slate-100">Memory & Cache Policy</h2>

        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
          <label className="space-y-1.5">
            <span className="block text-xs text-slate-400">Optimization Mode</span>
            <select
              value={draft.optimization_mode}
              onChange={(e) =>
                setDraft({ ...draft, optimization_mode: e.target.value as OptimizationMode })
              }
              className="w-full rounded border border-border bg-canvas px-2.5 py-1.5 text-xs text-slate-100 focus:border-sky-500 focus:outline-none"
            >
              <option value="conservative">Conservative (max 15% total RAM)</option>
              <option value="balanced">Balanced (Recommended — max 25% total RAM)</option>
              <option value="aggressive">Aggressive (max 35% total RAM)</option>
            </select>
          </label>

          <label className="space-y-1.5">
            <span className="block text-xs text-slate-400">
              Max Preload Budget (% of usable free RAM):{" "}
              <strong className="font-mono text-slate-200">{draft.max_ram_budget_pct}%</strong>
            </span>
            <input
              type="range"
              min={10}
              max={65}
              value={draft.max_ram_budget_pct}
              onChange={(e) => setDraft({ ...draft, max_ram_budget_pct: Number(e.target.value) })}
              className="w-full accent-sky-400"
            />
          </label>

          <label className="space-y-1.5">
            <span className="block text-xs text-slate-400">Min Free RAM Headroom (MiB)</span>
            <input
              type="number"
              min={1024}
              max={16384}
              step={256}
              value={draft.min_free_ram_mb}
              onChange={(e) => setDraft({ ...draft, min_free_ram_mb: Number(e.target.value) })}
              className="w-full rounded border border-border bg-canvas px-2.5 py-1.5 font-mono text-xs text-slate-100 focus:border-sky-500 focus:outline-none"
            />
          </label>

          <label className="space-y-1.5">
            <span className="block text-xs text-slate-400">Pause Preload at Memory Load (%)</span>
            <input
              type="number"
              min={60}
              max={90}
              value={draft.pause_memory_load_pct}
              onChange={(e) =>
                setDraft({ ...draft, pause_memory_load_pct: Number(e.target.value) })
              }
              className="w-full rounded border border-border bg-canvas px-2.5 py-1.5 font-mono text-xs text-slate-100 focus:border-sky-500 focus:outline-none"
            />
          </label>
        </div>
      </div>

      {/* Disk & Preloader Guardrails */}
      <div className="rounded-lg border border-border bg-surface p-4 space-y-4">
        <h2 className="text-sm font-medium text-slate-100">Disk I/O & UI Efficiency</h2>

        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
          <label className="space-y-1.5">
            <span className="block text-xs text-slate-400">Throttle/Pause Disk Utilization (%)</span>
            <input
              type="number"
              min={30}
              max={95}
              value={draft.pause_disk_util_pct}
              onChange={(e) => setDraft({ ...draft, pause_disk_util_pct: Number(e.target.value) })}
              className="w-full rounded border border-border bg-canvas px-2.5 py-1.5 font-mono text-xs text-slate-100 focus:border-sky-500 focus:outline-none"
            />
          </label>

          <label className="space-y-1.5">
            <span className="block text-xs text-slate-400">Read Chunk Size (KiB)</span>
            <select
              value={draft.read_chunk_kb}
              onChange={(e) => setDraft({ ...draft, read_chunk_kb: Number(e.target.value) })}
              className="w-full rounded border border-border bg-canvas px-2.5 py-1.5 font-mono text-xs text-slate-100 focus:border-sky-500 focus:outline-none"
            >
              <option value={256}>256 KiB</option>
              <option value={512}>512 KiB (Recommended)</option>
              <option value={1024}>1024 KiB</option>
            </select>
          </label>

          <label className="space-y-1.5">
            <span className="block text-xs text-slate-400">
              Telemetry Refresh Interval (ms) — higher uses less CPU/RAM
            </span>
            <select
              value={draft.telemetry_interval_ms}
              onChange={(e) =>
                setDraft({ ...draft, telemetry_interval_ms: Number(e.target.value) })
              }
              className="w-full rounded border border-border bg-canvas px-2.5 py-1.5 font-mono text-xs text-slate-100 focus:border-sky-500 focus:outline-none"
            >
              <option value={1000}>1000 ms (Responsive)</option>
              <option value={1500}>1500 ms (Balanced)</option>
              <option value={2500}>2500 ms (Ultra Low Overhead)</option>
            </select>
          </label>

          <label className="space-y-1.5">
            <span className="block text-xs text-slate-400">HDD Concurrent Preload Streams</span>
            <select
              value={draft.max_preload_concurrency}
              onChange={(e) =>
                setDraft({ ...draft, max_preload_concurrency: Number(e.target.value) })
              }
              className="w-full rounded border border-border bg-canvas px-2.5 py-1.5 font-mono text-xs text-slate-100 focus:border-sky-500 focus:outline-none"
            >
              <option value={1}>1 stream (Best for mechanical HDD)</option>
              <option value={2}>2 streams</option>
            </select>
          </label>
        </div>

        <div className="space-y-2.5 pt-2 border-t border-border">
          <label className="flex items-center gap-2.5 text-xs text-slate-300 cursor-pointer">
            <input
              type="checkbox"
              checked={draft.auto_stop_on_game_launch}
              onChange={(e) =>
                setDraft({ ...draft, auto_stop_on_game_launch: e.target.checked })
              }
              className="rounded border-border bg-canvas accent-sky-400"
            />
            Immediately cancel startup preloading when a registered game process starts
          </label>

          <label className="flex items-center gap-2.5 text-xs text-slate-300 cursor-pointer">
            <input
              type="checkbox"
              checked={draft.enable_etw_when_elevated}
              onChange={(e) =>
                setDraft({ ...draft, enable_etw_when_elevated: e.target.checked })
              }
              className="rounded border-border bg-canvas accent-sky-400"
            />
            Allow optional ETW kernel file profiling when launched elevated (Administrator)
          </label>
        </div>
      </div>

      {/* Diagnostics */}
      {health && (
        <div className="rounded-lg border border-border bg-surface p-4 font-mono text-xs text-slate-400 space-y-1">
          <div>Engine Version: v{health.version}</div>
          <div className="truncate">SQLite Database: {health.db_path}</div>
          <div>Privilege Mode: {health.is_elevated ? "Elevated Administrator" : "Standard User"}</div>
        </div>
      )}

      {/* Disclaimer & Risk Notice */}
      <div className="rounded-lg border border-amber-500/30 bg-amber-500/5 p-4 space-y-1.5">
        <div className="text-xs font-semibold text-amber-300">
          Disclaimer &amp; Notice of Risk (Use At Your Own Risk)
        </div>
        <p className="text-[11px] leading-relaxed text-slate-400">
          HDD Game Accelerator is provided &ldquo;AS IS&rdquo; without warranty of any kind. It
          performs read-only sequential reads to warm the Windows Standby List and does not increase
          GPU/CPU FPS. Avoid repeated benchmarking on aging or overheating HDDs. The creator is not
          responsible or liable for any hardware wear, bad sectors, crashes, or data loss arising
          from use of this software.
        </p>
      </div>
    </div>
  );
}
