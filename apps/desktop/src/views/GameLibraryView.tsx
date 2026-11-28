import { useState } from "react";
import { api } from "../api";
import { formatBytes } from "../format";
import type {
  DetectedGame,
  GameEntry,
  GameSource,
  MediaKind,
  RegisterGameRequest,
  RunningGameState,
} from "../types";

interface GameLibraryViewProps {
  games: GameEntry[];
  runningGames: RunningGameState[];
  onRefresh: () => Promise<void>;
  onSelectGame: (gameId: string) => void;
}

const mediaStyle: Record<MediaKind, string> = {
  hdd: "bg-amber-500/15 text-amber-300 border-amber-500/30",
  ssd: "bg-sky-500/15 text-sky-300 border-sky-500/30",
  unknown: "bg-slate-700/40 text-slate-300 border-slate-600/50",
};

const sourceStyle: Record<GameSource, string> = {
  steam: "bg-sky-500/15 text-sky-300 border-sky-500/30",
  epic: "bg-slate-700/50 text-slate-200 border-slate-600/60",
  folder: "bg-emerald-500/15 text-emerald-300 border-emerald-500/30",
};

export function GameLibraryView({
  games,
  runningGames,
  onRefresh,
  onSelectGame,
}: GameLibraryViewProps) {
  const [showAdd, setShowAdd] = useState(false);
  const [name, setName] = useState("");
  const [exePath, setExePath] = useState("");
  const [installDir, setInstallDir] = useState("");
  const [launchArgs, setLaunchArgs] = useState("");
  const [busyId, setBusyId] = useState<string | null>(null);
  const [formError, setFormError] = useState<string | null>(null);

  // Auto-detection state (user still explicitly chooses which detected games to add)
  const [detected, setDetected] = useState<DetectedGame[] | null>(null);
  const [scanLabel, setScanLabel] = useState<string>("");
  const [scanning, setScanning] = useState(false);

  const handleAutoDetect = async () => {
    setScanning(true);
    setFormError(null);
    try {
      const list = await api.discoverGames();
      setDetected(list);
      setScanLabel("Steam & Epic Libraries");
    } catch (err) {
      setFormError(String(err));
    } finally {
      setScanning(false);
    }
  };

  const handleScanFolder = async () => {
    setFormError(null);
    try {
      const folder = await api.browseGamesFolder();
      if (!folder) return;
      setScanning(true);
      const list = await api.scanGamesFolder(folder);
      setDetected(list);
      setScanLabel(folder);
    } catch (err) {
      setFormError(String(err));
    } finally {
      setScanning(false);
    }
  };

  const handleAddDetected = async (item: DetectedGame) => {
    setBusyId(item.exe_path);
    setFormError(null);
    try {
      await api.registerGame({
        name: item.name,
        exe_path: item.exe_path,
        install_dir: item.install_dir,
        launch_args: null,
      });
      setDetected((prev) =>
        prev
          ? prev.map((g) =>
              g.exe_path === item.exe_path ? { ...g, already_registered: true } : g
            )
          : prev
      );
      await onRefresh();
    } catch (err) {
      setFormError(String(err));
    } finally {
      setBusyId(null);
    }
  };

  const handleAddAllHdd = async () => {
    if (!detected) return;
    const candidates = detected.filter(
      (g) => g.effective_media === "hdd" && !g.already_registered
    );
    if (candidates.length === 0) return;

    setBusyId("__bulk__");
    setFormError(null);
    try {
      for (const item of candidates) {
        try {
          await api.registerGame({
            name: item.name,
            exe_path: item.exe_path,
            install_dir: item.install_dir,
            launch_args: null,
          });
        } catch {
          // Skip duplicates gracefully
        }
      }
      setDetected((prev) =>
        prev
          ? prev.map((g) =>
              g.effective_media === "hdd" ? { ...g, already_registered: true } : g
            )
          : prev
      );
      await onRefresh();
    } finally {
      setBusyId(null);
    }
  };

  const handleBrowse = async () => {
    setFormError(null);
    try {
      const picked = await api.browseGameExecutable();
      if (!picked) return;
      setExePath(picked);
      const parts = picked.split("\\");
      const file = parts[parts.length - 1] ?? "";
      const stem = file.replace(/\.exe$/i, "");
      if (!name.trim() && stem) setName(stem);
      if (!installDir.trim() && parts.length > 1) {
        setInstallDir(parts.slice(0, -1).join("\\"));
      }
    } catch (e) {
      setFormError(String(e));
    }
  };

  const handleRegister = async (e: React.FormEvent) => {
    e.preventDefault();
    setFormError(null);
    const req: RegisterGameRequest = {
      name: name.trim(),
      exe_path: exePath.trim(),
      install_dir: installDir.trim() ? installDir.trim() : null,
      launch_args: launchArgs.trim() ? launchArgs.trim() : null,
    };
    try {
      await api.registerGame(req);
      setName("");
      setExePath("");
      setInstallDir("");
      setLaunchArgs("");
      setShowAdd(false);
      await onRefresh();
    } catch (err) {
      setFormError(String(err));
    }
  };

  const handleLaunch = async (gameId: string) => {
    setBusyId(gameId);
    setFormError(null);
    try {
      await api.launchGame(gameId);
      await onRefresh();
    } catch (err) {
      setFormError(String(err));
    } finally {
      setBusyId(null);
    }
  };

  const handleToggle = async (game: GameEntry) => {
    setBusyId(game.id);
    try {
      await api.setGameEnabled(game.id, !game.enabled);
      await onRefresh();
    } catch (err) {
      setFormError(String(err));
    } finally {
      setBusyId(null);
    }
  };

  const handleRemove = async (gameId: string) => {
    setBusyId(gameId);
    try {
      await api.removeGame(gameId);
      await onRefresh();
    } catch (err) {
      setFormError(String(err));
    } finally {
      setBusyId(null);
    }
  };

  const unaddedHddCount = detected
    ? detected.filter((g) => g.effective_media === "hdd" && !g.already_registered).length
    : 0;

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-lg font-semibold tracking-tight text-slate-100">Game Library</h1>
          <p className="text-xs text-slate-400">
            Auto-detect Steam / Epic / custom folders and select which games HGA manages
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <button
            disabled={scanning}
            onClick={() => void handleAutoDetect()}
            className="rounded-md bg-sky-500 px-3 py-1.5 text-xs font-semibold text-slate-950 hover:bg-sky-400 disabled:opacity-50"
          >
            {scanning ? "Scanning..." : "Scan Steam / Epic"}
          </button>
          <button
            disabled={scanning}
            onClick={() => void handleScanFolder()}
            className="rounded-md border border-border bg-surface px-3 py-1.5 text-xs font-medium text-slate-200 hover:bg-surface-hi disabled:opacity-50"
          >
            Scan Folder...
          </button>
          <button
            onClick={() => {
              setFormError(null);
              setShowAdd((v) => !v);
            }}
            className="rounded-md border border-border bg-surface px-3 py-1.5 text-xs font-medium text-slate-200 hover:bg-surface-hi"
          >
            {showAdd ? "Close Form" : "+ Manual"}
          </button>
        </div>
      </div>

      {formError && (
        <div className="rounded-md border border-rose-500/30 bg-rose-500/10 px-3.5 py-2 text-xs text-rose-300">
          {formError}
        </div>
      )}

      {/* Auto-Detected Games Discovery Panel */}
      {detected !== null && (
        <div className="rounded-lg border border-sky-500/30 bg-surface overflow-hidden">
          <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border px-4 py-3">
            <div>
              <div className="text-xs font-semibold text-sky-300">
                Detected Games ({detected.length}) — {scanLabel}
              </div>
              <div className="text-[11px] text-slate-400">
                Choose the games you want HGA to accelerate (nothing is added automatically)
              </div>
            </div>
            <div className="flex items-center gap-2">
              {unaddedHddCount > 0 && (
                <button
                  disabled={busyId === "__bulk__"}
                  onClick={() => void handleAddAllHdd()}
                  className="rounded bg-amber-400 px-3 py-1 text-xs font-semibold text-slate-950 hover:bg-amber-300 disabled:opacity-50"
                >
                  + Add All HDD ({unaddedHddCount})
                </button>
              )}
              <button
                onClick={() => setDetected(null)}
                className="rounded border border-border px-2.5 py-1 text-xs text-slate-400 hover:text-slate-200"
              >
                Dismiss
              </button>
            </div>
          </div>

          {detected.length === 0 ? (
            <div className="p-5 text-center text-xs text-slate-500">
              No games found in {scanLabel}. Try <strong className="text-slate-300">Scan Folder...</strong> on your games directory.
            </div>
          ) : (
            <div className="max-h-72 overflow-y-auto divide-y divide-border/70">
              {detected.map((item) => (
                <div
                  key={item.exe_path}
                  className="flex flex-col gap-2 px-4 py-2.5 sm:flex-row sm:items-center sm:justify-between hover:bg-surface-hi/40"
                >
                  <div className="min-w-0 flex-1 space-y-0.5">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="text-xs font-semibold text-slate-100">{item.name}</span>
                      <span
                        className={`rounded border px-1.5 py-0.5 font-mono text-[10px] uppercase ${
                          sourceStyle[item.source]
                        }`}
                      >
                        {item.source}
                        {item.steam_app_id ? ` #${item.steam_app_id}` : ""}
                      </span>
                      <span
                        className={`rounded border px-1.5 py-0.5 font-mono text-[10px] font-semibold uppercase ${
                          mediaStyle[item.effective_media]
                        }`}
                      >
                        {item.drive_letter}:\ · {item.effective_media}
                      </span>
                    </div>
                    <div className="truncate font-mono text-[11px] text-slate-500" title={item.exe_path}>
                      {item.exe_path}
                    </div>
                  </div>

                  <div className="shrink-0">
                    {item.already_registered ? (
                      <span className="rounded border border-emerald-500/30 bg-emerald-500/10 px-2.5 py-1 font-mono text-[11px] text-emerald-400">
                        Added
                      </span>
                    ) : (
                      <button
                        disabled={busyId === item.exe_path || busyId === "__bulk__"}
                        onClick={() => void handleAddDetected(item)}
                        className="rounded bg-sky-500 px-3 py-1 text-xs font-semibold text-slate-950 hover:bg-sky-400 disabled:opacity-50"
                      >
                        + Add
                      </button>
                    )}
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      )}

      {/* Manual Register Game Panel */}
      {showAdd && (
        <form
          onSubmit={handleRegister}
          className="rounded-lg border border-sky-500/30 bg-surface p-4 space-y-3.5"
        >
          <div className="text-xs font-semibold uppercase tracking-wider text-sky-400">
            Register Selected Game Manually
          </div>
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <label className="space-y-1">
              <span className="block text-xs text-slate-400">Game Name *</span>
              <input
                required
                value={name}
                onChange={(e) => setName(e.target.value)}
                placeholder="e.g. Resident Evil 3"
                className="w-full rounded border border-border bg-canvas px-2.5 py-1.5 text-xs text-slate-100 focus:border-sky-500 focus:outline-none"
              />
            </label>

            <label className="space-y-1">
              <span className="block text-xs text-slate-400">Launch Arguments (optional)</span>
              <input
                value={launchArgs}
                onChange={(e) => setLaunchArgs(e.target.value)}
                placeholder="e.g. -dx12 -skipIntro"
                className="w-full rounded border border-border bg-canvas px-2.5 py-1.5 font-mono text-xs text-slate-100 focus:border-sky-500 focus:outline-none"
              />
            </label>

            <div className="space-y-1 sm:col-span-2">
              <span className="block text-xs text-slate-400">Executable Path (.exe) *</span>
              <div className="flex gap-2">
                <input
                  required
                  value={exePath}
                  onChange={(e) => setExePath(e.target.value)}
                  placeholder="D:\SteamLibrary\steamapps\common\RE3\re3.exe"
                  className="flex-1 rounded border border-border bg-canvas px-2.5 py-1.5 font-mono text-xs text-slate-100 focus:border-sky-500 focus:outline-none"
                />
                <button
                  type="button"
                  onClick={handleBrowse}
                  className="rounded border border-border bg-surface-hi px-3 py-1.5 text-xs font-medium text-slate-200 hover:border-sky-500/50"
                >
                  Browse...
                </button>
              </div>
            </div>

            <label className="space-y-1 sm:col-span-2">
              <span className="block text-xs text-slate-400">
                Install Directory (optional — defaults to executable folder)
              </span>
              <input
                value={installDir}
                onChange={(e) => setInstallDir(e.target.value)}
                placeholder="D:\SteamLibrary\steamapps\common\RE3"
                className="w-full rounded border border-border bg-canvas px-2.5 py-1.5 font-mono text-xs text-slate-100 focus:border-sky-500 focus:outline-none"
              />
            </label>
          </div>

          <div className="flex justify-end gap-2 pt-1">
            <button
              type="button"
              onClick={() => setShowAdd(false)}
              className="rounded border border-border px-3 py-1.5 text-xs text-slate-400 hover:text-slate-200"
            >
              Cancel
            </button>
            <button
              type="submit"
              className="rounded bg-sky-500 px-4 py-1.5 text-xs font-semibold text-slate-950 hover:bg-sky-400"
            >
              Add to Library
            </button>
          </div>
        </form>
      )}

      {/* Registered Games List */}
      {games.length === 0 ? (
        <div className="rounded-lg border border-border bg-surface p-8 text-center space-y-2">
          <div className="text-sm font-medium text-slate-200">No games registered yet</div>
          <p className="text-xs text-slate-400">
            Click <strong className="text-sky-300">Scan Steam / Epic</strong> to auto-detect your
            installed games, or <strong className="text-slate-200">Scan Folder...</strong> for
            custom game directories.
          </p>
        </div>
      ) : (
        <div className="grid grid-cols-1 gap-3">
          {games.map((game) => {
            const live = runningGames.find((r) => r.game_id === game.id);
            return (
              <div
                key={game.id}
                className="rounded-lg border border-border bg-surface p-4 flex flex-col gap-3 lg:flex-row lg:items-center lg:justify-between hover:border-slate-700"
              >
                <div
                  onClick={() => onSelectGame(game.id)}
                  className="min-w-0 flex-1 cursor-pointer space-y-1"
                >
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="text-sm font-semibold text-slate-100 hover:text-sky-300">
                      {game.name}
                    </span>
                    <span
                      className={`rounded border px-1.5 py-0.5 font-mono text-[10px] font-semibold uppercase ${
                        mediaStyle[game.effective_media]
                      }`}
                    >
                      {game.drive_letter}:\ · {game.effective_media}
                    </span>
                    {!game.enabled && (
                      <span className="rounded border border-slate-700 bg-slate-800/70 px-1.5 py-0.5 text-[10px] text-slate-400">
                        Paused
                      </span>
                    )}
                    {live && (
                      <span className="rounded border border-emerald-500/30 bg-emerald-500/15 px-1.5 py-0.5 font-mono text-[10px] font-semibold text-emerald-300">
                        RUNNING · PID {live.pid} · Read {formatBytes(live.read_bytes)}
                      </span>
                    )}
                  </div>
                  <div className="truncate font-mono text-[11px] text-slate-500">
                    {game.exe_path}
                  </div>
                </div>

                <div className="flex flex-wrap items-center gap-2 shrink-0">
                  <button
                    onClick={() => onSelectGame(game.id)}
                    className="rounded border border-border bg-canvas px-2.5 py-1.5 text-xs text-slate-300 hover:bg-surface-hi"
                  >
                    Details
                  </button>
                  <button
                    disabled={busyId === game.id}
                    onClick={() => void handleToggle(game)}
                    className="rounded border border-border bg-canvas px-2.5 py-1.5 text-xs text-slate-300 hover:bg-surface-hi disabled:opacity-50"
                  >
                    {game.enabled ? "Disable" : "Enable"}
                  </button>
                  <button
                    disabled={busyId === game.id}
                    onClick={() => void handleLaunch(game.id)}
                    className="rounded bg-emerald-500 px-3 py-1.5 text-xs font-semibold text-slate-950 hover:bg-emerald-400 disabled:opacity-50"
                  >
                    Launch
                  </button>
                  <button
                    disabled={busyId === game.id}
                    onClick={() => void handleRemove(game.id)}
                    className="rounded border border-rose-500/30 bg-rose-500/10 px-2.5 py-1.5 text-xs text-rose-300 hover:bg-rose-500/20 disabled:opacity-50"
                  >
                    Remove
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
