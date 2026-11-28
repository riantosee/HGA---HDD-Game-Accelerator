<p align="right">
  <strong>Language:</strong> English | <a href="README.id.md">Bahasa Indonesia</a>
</p>

# HDD Game Accelerator (HGA)

A native Windows 10/11 storage acceleration desktop application built with **Rust**, **Tauri 2**, **React + TypeScript**, **Tailwind CSS**, and **SQLite**.

HGA improves loading responsiveness and reduces storage-induced hitching/stutter for **user-selected games installed on mechanical HDDs** by warming prioritized game files into the **Windows Standby List (System File Cache)** via controlled sequential reads — with real Win32 telemetry, adaptive disk/RAM guardrails, Steam/Epic/folder auto-discovery, **built-in English & Indonesian UI (`EN / ID`)**, and measurable Cold-vs-Warm benchmarking.

**No fake "Game Booster" percentages. No kernel drivers. No DLL injection. No game file modification.**

---

## How It Works

![How HDD Game Accelerator Works](docs/images/how-hga-works-sketch.jpg)

1. **Pick Your HDD Game:** Auto-detect games from Steam, Epic Games, or any custom folder — HGA inspects real Win32 storage signals (`IOCTL` seek penalty, TRIM, bus) to identify mechanical HDDs while letting **you** explicitly choose which games to manage.
2. **Rank Key Files:** Scans the game folder (read-only) to prioritize critical startup binaries, DLLs, shader caches, and archive headers (with optional elevated Windows ETW kernel file profiling).
3. **Safe Sequential Preload to RAM:** Streams prioritized files sequentially at low background I/O priority into the **Windows Standby List (RAM)** — strictly bounded by free RAM headroom, auto-throttling when disk is busy, auto-pausing under memory pressure, and auto-stopping the instant a game starts.
4. **Play Smoother:** When your game requests those files, Windows serves them straight from RAM (~1,900 MB/s, 0% HDD seek) instead of waiting on a mechanical platter (~77 MB/s).

---

> [!WARNING]
> **Disclaimer — Use Entirely at Your Own Risk ("AS IS")**
>
> All capabilities, technical limitations, and side effects of this software are transparently disclosed below and in [`DISCLAIMER.md`](DISCLAIMER.md). By downloading, compiling, or running HDD Game Accelerator, you agree that **all usage risk rests solely with the user**. The creator and contributors are **NOT responsible or liable** for any hardware degradation, HDD/SSD wear or bad sectors, thermal issues, system freezes, crashes, data loss, or any other direct or indirect damages.

---

## Key Features

- **Real Windows Standby List Preloading (`hga-preloader`):** Controlled buffered sequential reads (`FILE_FLAG_SEQUENTIAL_SCAN`) at low background I/O priority (`THREAD_MODE_BACKGROUND_BEGIN`). Never locks RAM (`VirtualLock`) and never overrides global Windows cache limits.
- **Multi-Signal HDD/SSD Detection (`hga-windows`):** Uses Win32 `DeviceIoControl` (`IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS`, `StorageDeviceSeekPenaltyProperty`, `StorageDeviceTrimProperty`, `StorageDeviceProperty`) in standard-user mode, plus manual per-drive override support.
- **Adaptive Scheduler & Guardrails (`hga-scheduler`):** Dynamic conservative RAM budget (`GlobalMemoryStatusEx`), live PDH disk utilization throttling (`hga-monitor`), immediate user cancellation, and auto-stop when any registered game launches.
- **Steam / Epic / Custom Folder Discovery (`hga-engine`):** Reads Steam Registry, `libraryfolders.vdf`, `appmanifest_*.acf`, Epic manifests, and custom directories while preserving strict user-selected registration.
- **Two-Tier Game File Profiling (`hga-profiler`):** Standard-user Tier-1 heuristic/metadata profiling & revalidation + optional elevated Tier-2 ETW (`Microsoft-Windows-Kernel-File`).
- **Honest Cold-vs-Warm Benchmark Engine (`hga-benchmark`):** Compares direct **Cold Unbuffered** disk reads (`FILE_FLAG_NO_BUFFERING`) against **Warm Standby List** reads, plus Game Launch process I/O telemetry stored in SQLite.
- **Multi-Language & Low-RAM Dark UI (`apps/desktop`):** Instant **EN / ID** toggle in the sidebar, ~61 KB gzipped JS, pure inline SVG sparklines, zero GPU `backdrop-blur` layers, auto-pauses telemetry polling when hidden, and `Ctrl+1..7` shortcuts.

---

## Honest Limitations & Side Effects

| Area | Reality |
|---|---|
| **FPS** | **Does NOT increase maximum GPU/CPU FPS.** Only reduces HDD-induced loading delays and asset-streaming stutter. |
| **RAM Capacity** | Preload size is bounded by free physical RAM minus OS headroom (e.g., ~1.5–2.5 GB safe budget on a 12 GB RAM system). It warms critical files, not an entire 60–150 GB game. |
| **Volatile Cache** | Standby List cache clears on reboot and may be evicted naturally by Windows if you open heavy apps/browser tabs before playing. |
| **HDD Health & Heat** | Preloading and benchmarking perform real sequential reads on your physical HDD. Avoid repeated benchmarking on overheating (>45–50°C) or failing drives showing rising S.M.A.R.T. bad sectors. |
| **Low-RAM Tip** | Once preload shows **`COMPLETED`**, you may close HGA before launching your game — warmed files remain in Windows Standby List even after HGA exits. |
| **Unsigned Release** | Open-source releases are unsigned; Windows SmartScreen may warn on first run. Verify downloads using `SHA256SUMS.txt` or build from source. |

---

## Architecture (Modular Cargo Workspace)

```text
hdd-game-accelerator/
├── crates/
│   ├── hga-core/        # Domain models, errors, conservative RAM & disk policies
│   ├── hga-windows/     # Documented Win32 APIs (IOCTL, Memory, PDH, Process, I/O, Registry, optional ETW)
│   ├── hga-storage/     # SQLite (rusqlite bundled, WAL mode), migrations, repositories
│   ├── hga-monitor/     # Live memory pressure & physical disk telemetry
│   ├── hga-profiler/    # Tier-1 heuristic/process profiler, revalidation, Tier-2 optional ETW
│   ├── hga-preloader/   # Candidate ranker, budget guard, session freshness ledger
│   ├── hga-scheduler/   # Adaptive throttling, pressure pause, cancellation, auto-stop
│   ├── hga-benchmark/   # Cold unbuffered vs Warm cached & Launch telemetry benchmarks
│   └── hga-engine/      # Central typed orchestrator façade + integration test suite
└── apps/
    └── desktop/         # Tauri 2 thin typed IPC + lightweight EN/ID React/TS/Tailwind UI
```

See [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) for deeper technical details.

---

## Building from Source (Windows 10 / 11)

```powershell
# 1. Build frontend
cd apps/desktop
npm ci
npm run build
cd ../..

# 2. Run all unit & integration tests
cargo test --workspace --exclude hga-desktop

# 3. Build optimized Tauri 2 NSIS installer (MSVC)
cd apps/desktop
npx tauri build --bundles nsis
```

---

## License

Released under the [MIT License](LICENSE). See [`DISCLAIMER.md`](DISCLAIMER.md) for the full risk & no-liability notice.
