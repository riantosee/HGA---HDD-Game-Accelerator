# HGA Architecture & Engineering Design

## 1. Cargo Workspace Layering

```text
apps/desktop (Tauri 2 thin typed IPC + ultra-lightweight React/TS/Tailwind UI)
      │
      ▼
crates/hga-engine (Orchestrator façade)
  ├── crates/hga-monitor    (Live Win32 RAM, PDH disk metrics, drive detection)
  ├── crates/hga-storage    (SQLite WAL persistence & schema migrations)
  ├── crates/hga-profiler   (Tier-1 Heuristic/Process I/O + Tier-2 Optional ETW)
  ├── crates/hga-preloader  (Candidate ranker, Standby List sequential preloader)
  ├── crates/hga-scheduler  (Adaptive throttling, pressure guard, auto-stop)
  └── crates/hga-benchmark  (Cold Unbuffered vs Warm Cached + Launch telemetry)
        │
        ├── crates/hga-windows (Documented Win32 APIs via `windows` crate)
        └── crates/hga-core    (Pure domain types, error types, budget policies)
```

## 2. Core Engineering Safeguards

1. **Multi-Signal HDD Detection (`hga-windows::storage`):**
   - Queries `IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS`, `StorageDeviceSeekPenaltyProperty`, `StorageDeviceTrimProperty`, and `StorageDeviceProperty` using `dwDesiredAccess = 0` (standard-user safe).
   - Provides persistent manual per-drive overrides when older SATA/ATA controllers omit `MediaType` or seek-penalty descriptors.
2. **Standby List Preloading Without Locking RAM (`hga-windows::io` + `hga-core::policy`):**
   - Uses `CreateFileW` with `FILE_FLAG_SEQUENTIAL_SCAN` + `THREAD_MODE_BACKGROUND_BEGIN`.
   - Never calls `VirtualLock` on large memory buffers and never alters global Windows cache limits.
   - Always reserves `min_free_ram_mb` headroom and pauses immediately at `pause_memory_load_pct`.
3. **Standard-User Default + Optional ETW:**
   - Default operation requires no Administrator privileges (`PROCESS_QUERY_LIMITED_INFORMATION`, PDH English counters, metadata-only volume handles).
   - Optional Tier-2 kernel file ETW profiling is gated on explicit elevation.
4. **Low-RAM Desktop UI:**
   - Zero heavy chart or animation libraries; pure SVG sparklines with 24-sample ring buffers.
   - Zero `backdrop-blur` layers that inflate WebView2 GPU compositor memory.
   - Telemetry polling automatically suspends when the window is hidden (`document.hidden`).
