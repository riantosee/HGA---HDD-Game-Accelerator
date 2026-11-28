import { useCallback, useEffect, useState } from "react";
import { api } from "./api";
import {
  BoltIcon,
  ChartIcon,
  DashboardIcon,
  DetailsIcon,
  LibraryIcon,
  LogsIcon,
  SettingsIcon,
} from "./components/Icons";
import { formatBytes } from "./format";
import { DICT, loadSavedLang, saveLang, type Lang } from "./i18n";
import type {
  ActivityLogEntry,
  AppSettings,
  EngineHealth,
  GameEntry,
  MediaKind,
  PreloadProgress,
  PreloadStatus,
  RunningGameState,
  SystemSnapshot,
} from "./types";
import { AnalyticsView } from "./views/AnalyticsView";
import { DashboardView } from "./views/DashboardView";
import { GameDetailsView } from "./views/GameDetailsView";
import { GameLibraryView } from "./views/GameLibraryView";
import { LogsView } from "./views/LogsView";
import { OptimizationView } from "./views/OptimizationView";
import { SettingsView } from "./views/SettingsView";

type TabId =
  | "dashboard"
  | "library"
  | "details"
  | "optimization"
  | "analytics"
  | "logs"
  | "settings";

const HISTORY_LIMIT = 24;
const ACTIVE_PRELOAD: PreloadStatus[] = ["planning", "running", "throttled", "paused_disk"];

export default function App() {
  const [lang, setLang] = useState<Lang>(loadSavedLang);
  const t = DICT[lang];

  const navItems: { id: TabId; label: string; icon: React.ComponentType<{ className?: string }> }[] =
    [
      { id: "dashboard", label: t.nav.dashboard, icon: DashboardIcon },
      { id: "library", label: t.nav.library, icon: LibraryIcon },
      { id: "details", label: t.nav.details, icon: DetailsIcon },
      { id: "optimization", label: t.nav.optimization, icon: BoltIcon },
      { id: "analytics", label: t.nav.analytics, icon: ChartIcon },
      { id: "logs", label: t.nav.logs, icon: LogsIcon },
      { id: "settings", label: t.nav.settings, icon: SettingsIcon },
    ];

  const [tab, setTab] = useState<TabId>("dashboard");
  const [selectedGameId, setSelectedGameId] = useState<string | null>(null);
  const [snapshot, setSnapshot] = useState<SystemSnapshot | null>(null);
  const [health, setHealth] = useState<EngineHealth | null>(null);
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [games, setGames] = useState<GameEntry[]>([]);
  const [runningGames, setRunningGames] = useState<RunningGameState[]>([]);
  const [preload, setPreload] = useState<PreloadProgress | null>(null);
  const [logs, setLogs] = useState<ActivityLogEntry[]>([]);
  const [memHistory, setMemHistory] = useState<number[]>([]);
  const [diskHistory, setDiskHistory] = useState<number[]>([]);
  const [error, setError] = useState<string | null>(null);

  const handleSetLang = (next: Lang) => {
    setLang(next);
    saveLang(next);
  };

  const loadStatic = useCallback(async () => {
    try {
      const [h, s, g, l] = await Promise.all([
        api.getEngineHealth(),
        api.getSettings(),
        api.listGames(),
        api.listLogs(150),
      ]);
      setHealth(h);
      setSettings(s);
      setGames(g);
      setLogs(l);
      setError(null);
    } catch (e) {
      setError(String(e));
    }
  }, []);

  const pollTelemetry = useCallback(async () => {
    if (document.hidden) return;
    try {
      const [snap, prog, running] = await Promise.all([
        api.getSystemSnapshot(),
        api.getPreloadProgress(),
        api.listRunningGames(),
      ]);
      setSnapshot(snap);
      setPreload(prog);
      setRunningGames(running);
      setMemHistory((prev) => [...prev.slice(-(HISTORY_LIMIT - 1)), snap.memory.memory_load_pct]);
      setDiskHistory((prev) => [
        ...prev.slice(-(HISTORY_LIMIT - 1)),
        snap.total_disk.disk_time_pct,
      ]);
      setError(null);
    } catch (e) {
      setError(String(e));
    }
  }, []);

  useEffect(() => {
    void loadStatic();
    void pollTelemetry();
  }, [loadStatic, pollTelemetry]);

  useEffect(() => {
    const intervalMs = settings?.telemetry_interval_ms ?? 1500;
    const id = window.setInterval(() => {
      void pollTelemetry();
    }, intervalMs);

    const onVisible = () => {
      if (!document.hidden) void pollTelemetry();
    };
    document.addEventListener("visibilitychange", onVisible);

    return () => {
      window.clearInterval(id);
      document.removeEventListener("visibilitychange", onVisible);
    };
  }, [settings?.telemetry_interval_ms, pollTelemetry]);

  useEffect(() => {
    const order: TabId[] = [
      "dashboard",
      "library",
      "details",
      "optimization",
      "analytics",
      "logs",
      "settings",
    ];
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.ctrlKey && !e.shiftKey && !e.altKey) {
        const idx = Number(e.key) - 1;
        if (idx >= 0 && idx < order.length) {
          e.preventDefault();
          setTab(order[idx]);
        }
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  useEffect(() => {
    if (tab === "logs") {
      api.listLogs(150).then(setLogs).catch(() => {});
    }
  }, [tab]);

  const handleOverrideDrive = async (driveLetter: string, kind: MediaKind | null) => {
    try {
      await api.setDriveOverride(driveLetter, kind);
      await Promise.all([pollTelemetry(), loadStatic()]);
    } catch (e) {
      setError(String(e));
    }
  };

  const handleSaveSettings = async (next: AppSettings) => {
    const saved = await api.updateSettings(next);
    setSettings(saved);
    await pollTelemetry();
  };

  const handleClearLogs = async () => {
    await api.clearLogs();
    const fresh = await api.listLogs(150);
    setLogs(fresh);
  };

  const preloadActive = preload ? ACTIVE_PRELOAD.includes(preload.status) : false;

  return (
    <div className="flex h-screen w-screen bg-canvas text-slate-100">
      {/* Sidebar */}
      <aside className="flex w-52 shrink-0 flex-col border-r border-border bg-surface">
        <div className="flex items-center gap-2.5 border-b border-border px-4 py-3.5">
          <div className="flex h-7 w-7 items-center justify-center rounded-md bg-sky-500/15 border border-sky-500/30 text-sky-400">
            <BoltIcon className="h-4 w-4" />
          </div>
          <div className="leading-tight">
            <div className="text-xs font-semibold tracking-wide text-slate-100">HGA Engine</div>
            <div className="font-mono text-[10px] text-slate-500">{t.sidebar.subtitle}</div>
          </div>
        </div>

        <nav className="flex-1 space-y-0.5 p-2">
          {navItems.map(({ id, label, icon: Icon }, i) => {
            const active = tab === id;
            return (
              <button
                key={id}
                title={`${label} (Ctrl+${i + 1})`}
                onClick={() => setTab(id)}
                className={`relative flex w-full items-center justify-between rounded-md px-3 py-2 text-xs font-medium ${
                  active
                    ? "bg-sky-500/15 text-sky-300 border border-sky-500/25"
                    : "text-slate-400 border border-transparent hover:bg-surface-hi hover:text-slate-200"
                }`}
              >
                {active && (
                  <span className="absolute left-0 top-1.5 bottom-1.5 w-0.5 rounded-r bg-sky-400" />
                )}
                <span className="flex items-center gap-2.5">
                  <Icon className="h-4 w-4 shrink-0" />
                  <span>{label}</span>
                </span>
                {id === "library" && games.length > 0 && (
                  <span className="font-mono text-[10px] text-slate-500">{games.length}</span>
                )}
                {id === "optimization" && preloadActive && (
                  <span className="h-2 w-2 rounded-full bg-emerald-400" />
                )}
              </button>
            );
          })}
        </nav>

        {/* Language Toggle & Compact Status */}
        <div className="border-t border-border px-3.5 py-3 font-mono text-[10px] text-slate-500 space-y-2">
          <div className="flex items-center justify-between">
            <span>{t.sidebar.language}</span>
            <div className="inline-flex rounded border border-border bg-canvas p-0.5">
              <button
                onClick={() => handleSetLang("en")}
                className={`rounded px-1.5 py-0.5 text-[10px] font-semibold ${
                  lang === "en" ? "bg-sky-500 text-slate-950" : "text-slate-400 hover:text-slate-200"
                }`}
              >
                EN
              </button>
              <button
                onClick={() => handleSetLang("id")}
                className={`rounded px-1.5 py-0.5 text-[10px] font-semibold ${
                  lang === "id" ? "bg-sky-500 text-slate-950" : "text-slate-400 hover:text-slate-200"
                }`}
              >
                ID
              </button>
            </div>
          </div>

          <div className="space-y-1 pt-1 border-t border-border/60">
            <div className="flex items-center justify-between">
              <span>{t.sidebar.mode}</span>
              <span className="capitalize text-slate-300">
                {settings?.optimization_mode ?? "balanced"}
              </span>
            </div>
            <div className="flex items-center justify-between">
              <span>{t.sidebar.activeGames}</span>
              <span className={runningGames.length > 0 ? "text-emerald-400" : "text-slate-400"}>
                {runningGames.length}
              </span>
            </div>
            <div className="flex items-center justify-between">
              <span>{t.sidebar.build}</span>
              <span className="text-slate-400">v{health?.version ?? "0.1.0"}</span>
            </div>
          </div>
        </div>
      </aside>

      {/* Main Content */}
      <div className="flex flex-1 flex-col min-w-0">
        {preloadActive && preload && (
          <div className="flex items-center justify-between gap-3 border-b border-sky-500/25 bg-sky-950/35 px-6 py-2 text-xs">
            <div className="flex items-center gap-3 min-w-0 font-mono">
              <span className="rounded bg-sky-500/20 px-1.5 py-0.5 text-[10px] uppercase text-sky-300">
                {preload.status.replace(/_/g, " ")}
              </span>
              <span className="truncate text-slate-200 font-sans font-medium">
                {preload.game_name}
              </span>
              <span className="text-slate-400 tabular-nums">
                {formatBytes(preload.bytes_read)} / {formatBytes(preload.bytes_planned)} (
                {preload.throughput_mbps.toFixed(1)} MB/s)
              </span>
            </div>
            <button
              onClick={() => {
                api.cancelPreload().then(() => void pollTelemetry()).catch(() => {});
              }}
              className="shrink-0 rounded border border-rose-500/40 bg-rose-500/15 px-2.5 py-0.5 text-[11px] font-medium text-rose-300 hover:bg-rose-500/25"
            >
              {t.common.cancel}
            </button>
          </div>
        )}

        <main className="flex-1 overflow-y-auto p-6">
          {error && (
            <div className="mb-4 rounded-md border border-rose-500/30 bg-rose-500/10 px-3.5 py-2 text-xs text-rose-300">
              {error}
            </div>
          )}

          {tab === "dashboard" && (
            <DashboardView
              t={t}
              snapshot={snapshot}
              health={health}
              preload={preload}
              games={games}
              runningGames={runningGames}
              memHistory={memHistory}
              diskHistory={diskHistory}
              onOverrideDrive={handleOverrideDrive}
              onQuickPreload={(id) => {
                setSelectedGameId(id);
                setTab("optimization");
              }}
              onOpenLibrary={() => setTab("library")}
            />
          )}

          {tab === "library" && (
            <GameLibraryView
              t={t}
              games={games}
              runningGames={runningGames}
              onRefresh={async () => {
                await Promise.all([loadStatic(), pollTelemetry()]);
              }}
              onSelectGame={(id) => {
                setSelectedGameId(id);
                setTab("details");
              }}
            />
          )}

          {tab === "details" && (
            <GameDetailsView
              t={t}
              games={games}
              selectedGameId={selectedGameId}
              runningGames={runningGames}
              isElevated={snapshot?.is_elevated ?? health?.is_elevated ?? false}
              onSelectGame={setSelectedGameId}
              onRefresh={async () => {
                await Promise.all([loadStatic(), pollTelemetry()]);
              }}
            />
          )}

          {tab === "optimization" && (
            <OptimizationView
              t={t}
              games={games}
              initialGameId={selectedGameId}
              snapshot={snapshot}
              preload={preload}
              onRefresh={async () => {
                await Promise.all([loadStatic(), pollTelemetry()]);
              }}
            />
          )}

          {tab === "analytics" && <AnalyticsView t={t} games={games} />}

          {tab === "logs" && (
            <LogsView
              t={t}
              logs={logs}
              onRefresh={() => {
                api.listLogs(150).then(setLogs).catch(() => {});
              }}
              onClear={() => {
                void handleClearLogs();
              }}
            />
          )}

          {tab === "settings" && (
            <SettingsView t={t} settings={settings} health={health} onSave={handleSaveSettings} />
          )}
        </main>
      </div>
    </div>
  );
}
