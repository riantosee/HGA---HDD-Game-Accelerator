import { useCallback, useEffect, useState } from "react";
import { api } from "../api";
import { formatBytes } from "../format";
import type { Translations } from "../i18n";
import type { GameEntry, GameProfileDetail, RunningGameState } from "../types";

interface GameDetailsViewProps {
  t: Translations;
  games: GameEntry[];
  selectedGameId: string | null;
  runningGames: RunningGameState[];
  isElevated: boolean;
  onSelectGame: (id: string) => void;
  onRefresh: () => Promise<void>;
}

export function GameDetailsView({
  t,
  games,
  selectedGameId,
  runningGames,
  isElevated,
  onSelectGame,
  onRefresh,
}: GameDetailsViewProps) {
  const game = games.find((g) => g.id === selectedGameId) ?? games[0] ?? null;
  const [argsDraft, setArgsDraft] = useState(game?.launch_args ?? "");
  const [profile, setProfile] = useState<GameProfileDetail | null>(null);
  const [busyAction, setBusyAction] = useState<string | null>(null);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);
  const [statusIsError, setStatusIsError] = useState(false);

  const loadProfile = useCallback(async (gameId: string) => {
    try {
      const detail = await api.getGameProfile(gameId, 100);
      setProfile(detail);
    } catch {
      setProfile(null);
    }
  }, []);

  useEffect(() => {
    setArgsDraft(game?.launch_args ?? "");
    setStatusMsg(null);
    if (game) {
      void loadProfile(game.id);
    } else {
      setProfile(null);
    }
  }, [game?.id, game?.launch_args, loadProfile]);

  if (!game) {
    return (
      <div className="max-w-xl rounded-lg border border-border bg-surface p-6 text-xs text-slate-400">
        {t.details.empty}
      </div>
    );
  }

  const live = runningGames.find((r) => r.game_id === game.id);

  const notify = (msg: string, isError = false) => {
    setStatusMsg(msg);
    setStatusIsError(isError);
  };

  const handleSaveArgs = async () => {
    try {
      await api.updateGameLaunchArgs(game.id, argsDraft);
      await onRefresh();
      notify(t.common.saved);
    } catch (e) {
      notify(String(e), true);
    }
  };

  const handleLaunch = async () => {
    try {
      const proc = await api.launchGame(game.id);
      await onRefresh();
      notify(`PID ${proc.pid}`);
    } catch (e) {
      notify(String(e), true);
    }
  };

  const handleScan = async () => {
    setBusyAction("scan");
    try {
      const summary = await api.scanGameProfile(game.id);
      await loadProfile(game.id);
      notify(`${summary.valid_files} files (${formatBytes(summary.total_bytes)})`);
    } catch (e) {
      notify(String(e), true);
    } finally {
      setBusyAction(null);
    }
  };

  const handleRevalidate = async () => {
    setBusyAction("revalidate");
    try {
      const rep = await api.revalidateGameProfile(game.id);
      await loadProfile(game.id);
      notify(
        `${rep.checked} checked · ${rep.valid} valid · ${rep.updated} updated · ${rep.invalidated} stale`
      );
    } catch (e) {
      notify(String(e), true);
    } finally {
      setBusyAction(null);
    }
  };

  const handleEtw = async () => {
    setBusyAction("etw");
    try {
      const summary = await api.runEtwProfile(game.id, 15);
      await loadProfile(game.id);
      notify(`ETW: ${summary.valid_files} files`);
    } catch (e) {
      notify(String(e), true);
    } finally {
      setBusyAction(null);
    }
  };

  const relPath = (full: string) => {
    const prefix = game.install_dir.endsWith("\\") ? game.install_dir : `${game.install_dir}\\`;
    return full.toLowerCase().startsWith(prefix.toLowerCase()) ? full.slice(prefix.length) : full;
  };

  return (
    <div className="max-w-5xl space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-lg font-semibold tracking-tight text-slate-100">{game.name}</h1>
          <p className="font-mono text-xs text-slate-400">{game.exe_path}</p>
        </div>

        <div className="flex items-center gap-2">
          {games.length > 1 && (
            <select
              value={game.id}
              onChange={(e) => onSelectGame(e.target.value)}
              className="rounded border border-border bg-surface px-2.5 py-1.5 text-xs text-slate-200 focus:border-sky-500 focus:outline-none"
            >
              {games.map((g) => (
                <option key={g.id} value={g.id}>
                  {g.name}
                </option>
              ))}
            </select>
          )}
          <button
            onClick={() => void handleLaunch()}
            className="rounded bg-emerald-500 px-3.5 py-1.5 text-xs font-semibold text-slate-950 hover:bg-emerald-400"
          >
            {t.details.launchGame}
          </button>
        </div>
      </div>

      {statusMsg && (
        <div
          className={`rounded border px-3 py-2 text-xs ${
            statusIsError
              ? "border-rose-500/30 bg-rose-500/10 text-rose-300"
              : "border-sky-500/30 bg-sky-500/10 text-sky-300"
          }`}
        >
          {statusMsg}
        </div>
      )}

      <div className="grid grid-cols-1 gap-3.5 sm:grid-cols-3">
        <div className="rounded-lg border border-border bg-surface p-4">
          <div className="text-[11px] uppercase tracking-wider text-slate-400">
            {t.details.storageVolume}
          </div>
          <div className="mt-1.5 font-mono text-lg font-semibold text-slate-100">
            {game.drive_letter}:\ ({game.effective_media.toUpperCase()})
          </div>
          <div className="mt-1 text-[11px] text-slate-500">
            {game.effective_media === "hdd" ? t.details.hddEligible : t.details.nonHddNote}
          </div>
        </div>

        <div className="rounded-lg border border-border bg-surface p-4">
          <div className="text-[11px] uppercase tracking-wider text-slate-400">
            {t.details.processStatus}
          </div>
          <div className="mt-1.5 font-mono text-lg font-semibold text-slate-100">
            {live ? `PID ${live.pid}` : t.details.notRunning}
          </div>
          <div className="mt-1 font-mono text-[11px] text-slate-500">
            {live
              ? `RAM WS: ${formatBytes(live.working_set_bytes)}`
              : game.last_played_at
                ? `${t.details.lastLaunched}: ${new Date(game.last_played_at).toLocaleString()}`
                : t.details.neverLaunched}
          </div>
        </div>

        <div className="rounded-lg border border-border bg-surface p-4">
          <div className="text-[11px] uppercase tracking-wider text-slate-400">
            {t.details.liveProcessIo}
          </div>
          <div className="mt-1.5 font-mono text-lg font-semibold text-emerald-400">
            {live ? formatBytes(live.read_bytes) : "—"}
          </div>
          <div className="mt-1 font-mono text-[11px] text-slate-500">
            {live ? `${live.read_ops.toLocaleString()} read ops` : t.details.waitingProcess}
          </div>
        </div>
      </div>

      <div className="rounded-lg border border-border bg-surface p-4 space-y-3">
        <h2 className="text-sm font-medium text-slate-100">{t.details.configTitle}</h2>
        <div className="text-xs text-slate-400">
          {t.details.installDir}:{" "}
          <span className="font-mono text-slate-200">{game.install_dir}</span>
        </div>
        <div className="flex gap-2">
          <input
            value={argsDraft}
            onChange={(e) => setArgsDraft(e.target.value)}
            placeholder="-dx12 -windowed"
            className="flex-1 rounded border border-border bg-canvas px-2.5 py-1.5 font-mono text-xs text-slate-100 focus:border-sky-500 focus:outline-none"
          />
          <button
            onClick={() => void handleSaveArgs()}
            className="rounded border border-border bg-surface-hi px-3.5 py-1.5 text-xs font-medium text-slate-200 hover:border-sky-500/50"
          >
            {t.details.saveArgs}
          </button>
        </div>
      </div>

      <div className="rounded-lg border border-border bg-surface overflow-hidden">
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-border px-4 py-3">
          <div>
            <div className="flex items-center gap-2">
              <h2 className="text-sm font-medium text-slate-100">{t.details.profileTitle}</h2>
              {profile?.summary.updated_at && (
                <span className="rounded border border-sky-500/30 bg-sky-500/10 px-1.5 py-0.5 font-mono text-[10px] uppercase text-sky-300">
                  {profile.summary.source_tier}
                </span>
              )}
            </div>
            <p className="text-[11px] text-slate-400">
              {profile && profile.summary.total_files > 0
                ? `${profile.summary.valid_files}/${profile.summary.total_files} valid · ${formatBytes(profile.summary.total_bytes)}`
                : t.details.notProfiled}
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <button
              disabled={busyAction !== null}
              onClick={() => void handleScan()}
              className="rounded bg-sky-500 px-3 py-1.5 text-xs font-semibold text-slate-950 hover:bg-sky-400 disabled:opacity-50"
            >
              {busyAction === "scan" ? t.details.scanning : t.details.scanTier1}
            </button>
            <button
              disabled={busyAction !== null || !profile || profile.summary.total_files === 0}
              onClick={() => void handleRevalidate()}
              className="rounded border border-border bg-canvas px-3 py-1.5 text-xs text-slate-200 hover:bg-surface-hi disabled:opacity-50"
            >
              {busyAction === "revalidate" ? t.details.checking : t.details.revalidate}
            </button>
            <button
              disabled={busyAction !== null}
              onClick={() => void handleEtw()}
              className="rounded border border-amber-500/30 bg-amber-500/10 px-3 py-1.5 text-xs text-amber-300 hover:bg-amber-500/20 disabled:opacity-50"
            >
              {busyAction === "etw"
                ? t.details.etwCapturing
                : isElevated
                  ? t.details.etwCapture
                  : t.details.etwAdminOnly}
            </button>
          </div>
        </div>

        {!profile || profile.files.length === 0 ? (
          <div className="p-6 text-center text-xs text-slate-500">{t.details.noProfiledFiles}</div>
        ) : (
          <div className="max-h-80 overflow-y-auto">
            <table className="w-full text-left text-xs">
              <thead className="sticky top-0 bg-surface-hi text-[10px] uppercase tracking-wider text-slate-400">
                <tr>
                  <th className="px-4 py-2 font-medium">{t.details.colRelPath}</th>
                  <th className="px-3 py-2 font-medium text-right">{t.details.colSize}</th>
                  <th className="px-3 py-2 font-medium text-right">{t.details.colScore}</th>
                  <th className="px-3 py-2 font-medium text-right">{t.details.colRange}</th>
                  <th className="px-4 py-2 font-medium text-right">{t.details.colStatus}</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-border/70 font-mono text-[11px]">
                {profile.files.map((f) => (
                  <tr key={f.id} className="hover:bg-surface-hi/40">
                    <td className="max-w-xs truncate px-4 py-1.5 text-slate-200" title={f.file_path}>
                      {relPath(f.file_path)}
                    </td>
                    <td className="px-3 py-1.5 text-right tabular-nums text-slate-400">
                      {formatBytes(f.file_size)}
                    </td>
                    <td className="px-3 py-1.5 text-right tabular-nums text-sky-300">
                      {(f.startup_score * 100).toFixed(0)}
                    </td>
                    <td className="px-3 py-1.5 text-right tabular-nums text-slate-400">
                      {f.etw_read_bytes ? formatBytes(f.etw_read_bytes) : "Full"}
                    </td>
                    <td className="px-4 py-1.5 text-right">
                      <span className={f.is_valid ? "text-emerald-400" : "text-rose-400"}>
                        {f.is_valid ? "valid" : "stale"}
                      </span>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>
    </div>
  );
}
