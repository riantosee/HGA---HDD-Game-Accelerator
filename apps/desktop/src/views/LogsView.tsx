import { useState } from "react";
import { formatTime } from "../format";
import type { Translations } from "../i18n";
import type { ActivityLogEntry, LogLevel } from "../types";

interface LogsViewProps {
  t: Translations;
  logs: ActivityLogEntry[];
  onRefresh: () => void;
  onClear: () => void;
}

const levelColor: Record<LogLevel, string> = {
  debug: "text-slate-400",
  info: "text-sky-400",
  warn: "text-amber-400",
  error: "text-rose-400",
};

export function LogsView({ t, logs, onRefresh, onClear }: LogsViewProps) {
  const [filter, setFilter] = useState<LogLevel | "all">("all");
  const filtered = filter === "all" ? logs : logs.filter((l) => l.level === filter);

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-lg font-semibold tracking-tight text-slate-100">{t.logs.title}</h1>
          <p className="text-xs text-slate-400">{t.logs.subtitle}</p>
        </div>

        <div className="flex items-center gap-2">
          <select
            value={filter}
            onChange={(e) => setFilter(e.target.value as LogLevel | "all")}
            className="rounded border border-border bg-surface px-2.5 py-1.5 text-xs text-slate-200 focus:border-sky-500 focus:outline-none"
          >
            <option value="all">{t.logs.allLevels}</option>
            <option value="info">Info</option>
            <option value="warn">Warn</option>
            <option value="error">Error</option>
            <option value="debug">Debug</option>
          </select>
          <button
            onClick={onRefresh}
            className="rounded border border-border bg-surface px-3 py-1.5 text-xs font-medium text-slate-200 hover:bg-surface-hi"
          >
            {t.common.refresh}
          </button>
          <button
            onClick={onClear}
            className="rounded border border-rose-500/30 bg-rose-500/10 px-3 py-1.5 text-xs font-medium text-rose-300 hover:bg-rose-500/20"
          >
            {t.common.clear}
          </button>
        </div>
      </div>

      <div className="rounded-lg border border-border bg-surface overflow-hidden">
        {filtered.length === 0 ? (
          <div className="p-6 text-center text-xs text-slate-500">{t.logs.empty}</div>
        ) : (
          <div className="max-h-[540px] overflow-y-auto divide-y divide-border/70 font-mono text-xs">
            {filtered.map((entry) => (
              <div key={entry.id} className="flex items-start gap-3 px-3.5 py-2 hover:bg-surface-hi/50">
                <span className="shrink-0 text-slate-500 tabular-nums">
                  {formatTime(entry.timestamp)}
                </span>
                <span className={`w-12 shrink-0 uppercase font-semibold ${levelColor[entry.level]}`}>
                  {entry.level}
                </span>
                <span className="w-20 shrink-0 truncate text-slate-400">[{entry.module}]</span>
                <span className="min-w-0 flex-1 break-words text-slate-200">{entry.message}</span>
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
