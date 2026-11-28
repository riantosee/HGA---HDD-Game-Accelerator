# HDD Game Accelerator (HGA)

A native Windows 10/11 storage acceleration desktop application built with **Rust**, **Tauri 2**, **React + TypeScript**, **Tailwind CSS**, and **SQLite**.

HGA improves loading responsiveness and reduces storage-induced hitching/stutter for **user-selected games installed on mechanical HDDs** by warming prioritized game files into the **Windows Standby List (System File Cache)** via controlled sequential reads — with real Win32 telemetry, adaptive disk/RAM guardrails, Steam/Epic/folder auto-discovery, and measurable Cold-vs-Warm benchmarking.

**No fake "Game Booster" percentages. No kernel drivers. No DLL injection. No game file modification.**

> [!WARNING]
> **Disclaimer — Use Entirely at Your Own Risk ("AS IS")**
>
> All capabilities, technical limitations, and side effects of this software are transparently disclosed below and in [`DISCLAIMER.md`](DISCLAIMER.md). By downloading, compiling, or running HDD Game Accelerator, you agree that **all usage risk rests solely with the user**. The creator and contributors are **NOT responsible or liable** for any hardware degradation, HDD/SSD wear or bad sectors, thermal issues, system freezes, crashes, data loss, or any other direct or indirect damages.
>
> *(Bahasa Indonesia: Seluruh cara kerja, keterbatasan, dan risiko telah dijelaskan secara transparan sejak awal. Segala hal yang terjadi saat atau setelah penggunaan **bukan tanggung jawab creator/pengembang** — gunakan secara wajar dengan risiko ditanggung sendiri.)*

---

## Key Features

- **Real Windows Standby List Preloading (`hga-preloader`):** Controlled buffered sequential reads (`FILE_FLAG_SEQUENTIAL_SCAN`) at low background I/O priority (`THREAD_MODE_BACKGROUND_BEGIN`). Never locks RAM (`VirtualLock`) and never overrides global Windows cache limits — Windows Memory Manager stays fully in control of eviction.
- **Multi-Signal HDD/SSD Detection (`hga-windows`):** Uses Win32 `DeviceIoControl` (`IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS`, `StorageDeviceSeekPenaltyProperty`, `StorageDeviceTrimProperty`, `StorageDeviceProperty`) in standard-user mode, plus manual per-drive override support for older SATA/ATA controllers.
- **Adaptive Scheduler & Resource Guardrails (`hga-scheduler`):**
  - Dynamic conservative RAM budget based on live `GlobalMemoryStatusEx` minus OS headroom.
  - Automatically pauses under memory pressure (`PausedMemory`).
  - Monitors live physical disk utilization via PDH English counters (`hga-monitor`) and throttles/pauses when the disk is busy.
  - Immediately cancels startup preloading when a registered game launches (`AbortedGameStarted`) or on user cancel.
- **User-Selected Game Management & Auto-Discovery (`hga-engine`):**
  - One-click **Scan Steam / Epic** (reads Steam Registry, `libraryfolders.vdf`, `appmanifest_*.acf`, and Epic manifests) and **Scan Folder...** for custom directories — nothing is registered or preloaded without explicit user selection.
- **Two-Tier Game File Profiling (`hga-profiler`):**
  - **Tier-1 (Standard User Default):** Bounded asset discovery, startup scoring, metadata revalidation (`size`/`mtime`), and live process I/O tracking.
  - **Tier-2 (Optional Elevated ETW):** Opt-in Windows Kernel File I/O ETW capture (`Microsoft-Windows-Kernel-File`) when explicitly run as Administrator.
- **Honest Cold-vs-Warm Benchmark Engine (`hga-benchmark`):**
  - Compares direct **Cold Unbuffered** disk reads (`FILE_FLAG_NO_BUFFERING`) against **Warm Standby List** reads, plus real Game Launch process I/O telemetry, persisted in SQLite.
- **Ultra-Lightweight Modern Dark UI (`apps/desktop`):**
  - Built with React, TypeScript, Tailwind CSS, and pure inline SVG sparklines (~61 KB gzipped JS, zero heavy charting libraries or GPU `backdrop-blur` layers, auto-pauses telemetry polling when window is hidden, `Ctrl+1..7` keyboard shortcuts).

---

## Honest Limitations & Side Effects

Please understand these technical boundaries before use:

| Area | Reality |
|---|---|
| **FPS** | **Does NOT increase maximum GPU/CPU FPS.** Only reduces HDD-induced loading delays and asset-streaming stutter. |
| **RAM Capacity** | Preload size is bounded by free physical RAM minus OS headroom (e.g., ~1.5–2.5 GB safe budget on a 12 GB RAM system). It warms critical startup/shader/header files, not an entire 60–150 GB game. |
| **Volatile Cache** | Standby List cache clears on reboot and may be evicted naturally by Windows if you open heavy apps/browser tabs before launching your game. |
| **HDD Health & Heat** | Preloading and benchmarking perform real sequential reads on your physical HDD. Avoid repeated benchmarking or preloading on overheating (>45–50°C) or failing drives showing rising S.M.A.R.T. bad sectors. |
| **Tip for Low RAM** | Once preload reaches **`COMPLETED`**, you may close HGA before launching your game — warmed files remain in Windows Standby List even after HGA exits. |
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
    └── desktop/         # Tauri 2 thin typed IPC + lightweight React/TS/Tailwind UI
```

See [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) for deeper technical details.

---

## Building from Source (Windows 10 / 11)

### Prerequisites
- **Rust** (`stable-x86_64-pc-windows-msvc` recommended, or `x86_64-pc-windows-gnu` with MinGW-w64)
- **Visual Studio C++ Build Tools** (Desktop development with C++ + Windows 10/11 SDK) when using MSVC
- **Node.js 20+** and **Microsoft Edge WebView2 Runtime** (pre-installed on Windows 10/11)

### Build & Test
```powershell
# 1. Build frontend
cd apps/desktop
npm ci
npm run build
cd ../..

# 2. Run all unit & integration tests
cargo test --workspace --exclude hga-desktop

# 3. Build optimized Tauri 2 installer (NSIS)
cd apps/desktop
npx tauri build --bundles nsis
```

### Automated GitHub Release (Free MSVC Build via GitHub Actions)
Pushing a tag such as `v0.1.0` automatically triggers [`.github/workflows/release.yml`](.github/workflows/release.yml) on `windows-latest` (MSVC), runs all tests, builds the NSIS installer + standalone Portable ZIP, generates `SHA256SUMS.txt`, and publishes a GitHub Release.

```powershell
git tag v0.1.0
git push origin v0.1.0
```

---

## License

Released under the [MIT License](LICENSE). See [`DISCLAIMER.md`](DISCLAIMER.md) for the full risk & no-liability notice.
