export type Lang = "en" | "id";

export interface Translations {
  nav: {
    dashboard: string;
    library: string;
    details: string;
    optimization: string;
    analytics: string;
    logs: string;
    settings: string;
  };
  sidebar: {
    subtitle: string;
    mode: string;
    activeGames: string;
    build: string;
    language: string;
  };
  common: {
    cancel: string;
    refresh: string;
    clear: string;
    save: string;
    saving: string;
    saved: string;
    loading: string;
    dismiss: string;
    remove: string;
    launch: string;
    details: string;
    enable: string;
    disable: string;
    standardUser: string;
    elevatedEtw: string;
  };
  dashboard: {
    title: string;
    subtitle: string;
    sampling: string;
    scheduler: string;
    physicalRam: string;
    free: string;
    used: string;
    total: string;
    safeBudget: string;
    budgetDesc: string;
    diskActivity: string;
    scopeTitle: string;
    hddDrives: string;
    gamesLabel: string;
    running: string;
    manageLibrary: string;
    quickWarmTitle: string;
    quickWarmDesc: string;
    warmPrefix: string;
    detectedDrives: string;
    ioctlSubtitle: string;
    mediaLabel: string;
    forceHdd: string;
    forceSsd: string;
  };
  library: {
    title: string;
    subtitle: string;
    scanSteam: string;
    scanning: string;
    scanFolder: string;
    manual: string;
    closeForm: string;
    detectedHeader: string;
    detectedSub: string;
    addAllHdd: string;
    noDetected: string;
    added: string;
    addBtn: string;
    manualTitle: string;
    gameName: string;
    launchArgs: string;
    exePath: string;
    browse: string;
    installDir: string;
    addToLibrary: string;
    emptyTitle: string;
    emptyDesc: string;
    paused: string;
  };
  details: {
    empty: string;
    launchGame: string;
    storageVolume: string;
    hddEligible: string;
    nonHddNote: string;
    processStatus: string;
    notRunning: string;
    neverLaunched: string;
    lastLaunched: string;
    liveProcessIo: string;
    waitingProcess: string;
    configTitle: string;
    installDir: string;
    saveArgs: string;
    profileTitle: string;
    notProfiled: string;
    scanTier1: string;
    scanning: string;
    revalidate: string;
    checking: string;
    etwCapture: string;
    etwAdminOnly: string;
    etwCapturing: string;
    noProfiledFiles: string;
    colRelPath: string;
    colSize: string;
    colScore: string;
    colRange: string;
    colStatus: string;
  };
  optimization: {
    title: string;
    subtitle: string;
    availBudget: string;
    memProtection: string;
    memProtectionSub: string;
    diskScheduler: string;
    diskSchedulerSub: string;
    emptyGames: string;
    targetGame: string;
    previewPlan: string;
    cancelPreload: string;
    startPreload: string;
    preparing: string;
    resetLedger: string;
    planHeader: string;
    pausedMemMsg: string;
    allFreshMsg: string;
    noCandidatesMsg: string;
    colFile: string;
    colScore: string;
    colWindow: string;
    colSize: string;
  };
  analytics: {
    title: string;
    subtitle: string;
    emptyGames: string;
    targetGame: string;
    sampleCap: string;
    runColdWarm: string;
    benchmarking: string;
    measureLaunch: string;
    observing: string;
    latestComparison: string;
    coldLabel: string;
    warmLabel: string;
    storedHistory: string;
    runs: string;
    emptyHistory: string;
    colTime: string;
    colGame: string;
    colCondition: string;
    colDuration: string;
    colRead: string;
    colThroughput: string;
    colPeakDisk: string;
    colFreeRam: string;
  };
  logs: {
    title: string;
    subtitle: string;
    allLevels: string;
    empty: string;
  };
  settings: {
    title: string;
    subtitle: string;
    saveChanges: string;
    memPolicyTitle: string;
    optMode: string;
    modeConservative: string;
    modeBalanced: string;
    modeAggressive: string;
    maxBudgetPct: string;
    minFreeRam: string;
    pauseMemLoad: string;
    diskUiTitle: string;
    pauseDiskUtil: string;
    chunkSize: string;
    telemetryInterval: string;
    concurrency: string;
    autoStopLaunch: string;
    enableEtw: string;
    disclaimerTitle: string;
    disclaimerBody: string;
  };
}

export const DICT: Record<Lang, Translations> = {
  en: {
    nav: {
      dashboard: "Dashboard",
      library: "Game Library",
      details: "Game Details",
      optimization: "Optimization",
      analytics: "Analytics",
      logs: "Activity Logs",
      settings: "Settings",
    },
    sidebar: {
      subtitle: "HDD Accelerator",
      mode: "Mode",
      activeGames: "Active Games",
      build: "Build",
      language: "Lang",
    },
    common: {
      cancel: "Cancel",
      refresh: "Refresh",
      clear: "Clear",
      save: "Save",
      saving: "Saving...",
      saved: "Saved",
      loading: "Loading...",
      dismiss: "Dismiss",
      remove: "Remove",
      launch: "Launch",
      details: "Details",
      enable: "Enable",
      disable: "Disable",
      standardUser: "Standard User",
      elevatedEtw: "Elevated (ETW Ready)",
    },
    dashboard: {
      title: "System Telemetry",
      subtitle: "Live Win32 memory status, PDH PhysicalDisk counters, and multi-signal storage detection",
      sampling: "Sampling live Windows memory, PDH disk counters, and storage hardware...",
      scheduler: "Scheduler",
      physicalRam: "Physical RAM",
      free: "free",
      used: "Used",
      total: "Total",
      safeBudget: "Safe Preload Budget",
      budgetDesc: "Dynamic ceiling from free physical RAM minus OS headroom. Managed safely by Windows eviction.",
      diskActivity: "Disk Activity",
      scopeTitle: "Acceleration Scope",
      hddDrives: "HDD Drives",
      gamesLabel: "Games",
      running: "Running",
      manageLibrary: "Manage Library →",
      quickWarmTitle: "Quick Warm-Up:",
      quickWarmDesc: "Prepare HDD game files into Standby List before launching",
      warmPrefix: "Warm",
      detectedDrives: "Detected Fixed Drives",
      ioctlSubtitle: "Win32 IOCTL Seek-Penalty + TRIM + Bus Inspection",
      mediaLabel: "Media:",
      forceHdd: "Force HDD",
      forceSsd: "Force SSD",
    },
    library: {
      title: "Game Library",
      subtitle: "Auto-detect Steam / Epic / custom folders and select which games HGA manages",
      scanSteam: "Scan Steam / Epic",
      scanning: "Scanning...",
      scanFolder: "Scan Folder...",
      manual: "+ Manual",
      closeForm: "Close Form",
      detectedHeader: "Detected Games",
      detectedSub: "Choose the games you want HGA to accelerate (nothing is added automatically)",
      addAllHdd: "+ Add All HDD",
      noDetected: "No games found in this location. Try Scan Folder... on your games directory.",
      added: "Added",
      addBtn: "+ Add",
      manualTitle: "Register Selected Game Manually",
      gameName: "Game Name *",
      launchArgs: "Launch Arguments (optional)",
      exePath: "Executable Path (.exe) *",
      browse: "Browse...",
      installDir: "Install Directory (optional — defaults to executable folder)",
      addToLibrary: "Add to Library",
      emptyTitle: "No games registered yet",
      emptyDesc: "Click Scan Steam / Epic to auto-detect installed games, or Scan Folder... for custom directories.",
      paused: "Paused",
    },
    details: {
      empty: "No games registered yet. Add a game in Game Library to inspect its drive mapping, process I/O telemetry, and file access profile.",
      launchGame: "Launch Game",
      storageVolume: "Storage Volume",
      hddEligible: "Eligible for Standby List HDD acceleration",
      nonHddNote: "Non-HDD drive (lower preload benefit)",
      processStatus: "Process Status",
      notRunning: "Not Running",
      neverLaunched: "Never launched via HGA",
      lastLaunched: "Last launched",
      liveProcessIo: "Live Process I/O",
      waitingProcess: "Waiting for active game process",
      configTitle: "Configuration",
      installDir: "Install Directory",
      saveArgs: "Save Args",
      profileTitle: "File Access Profile",
      notProfiled: "Not profiled yet — run Tier-1 Asset Scan to rank startup candidates",
      scanTier1: "Scan Assets (Tier-1)",
      scanning: "Scanning...",
      revalidate: "Revalidate",
      checking: "Checking...",
      etwCapture: "ETW Capture (15s)",
      etwAdminOnly: "ETW (Admin Only)",
      etwCapturing: "Capturing ETW (15s)...",
      noProfiledFiles: "No profiled files yet. Click Scan Assets to inspect the game directory without modifying any files.",
      colRelPath: "Relative File Path",
      colSize: "Size",
      colScore: "Score",
      colRange: "Range Hint",
      colStatus: "Status",
    },
    optimization: {
      title: "Optimization Center",
      subtitle: "Controlled sequential Windows Standby List preloading with live RAM & disk guardrails",
      availBudget: "Available Standby Budget",
      memProtection: "Memory Protection",
      memProtectionSub: "Auto-stops if RAM reaches critical load",
      diskScheduler: "Disk Scheduler State",
      diskSchedulerSub: "Background I/O priority · auto-stops on game launch",
      emptyGames: "Register at least one game in Game Library before running Standby List preloading.",
      targetGame: "Target Registered Game",
      previewPlan: "Preview Plan",
      cancelPreload: "Cancel Preload",
      startPreload: "Start Preload",
      preparing: "Preparing...",
      resetLedger: "Reset Ledger",
      planHeader: "Preload Candidate Plan",
      pausedMemMsg: "Preload paused due to memory pressure protection (0 B safe budget).",
      allFreshMsg: "All candidate files were already preloaded in this session. Click Reset Ledger to warm them again.",
      noCandidatesMsg: "No candidate files available.",
      colFile: "Candidate File",
      colScore: "Score",
      colWindow: "Read Window",
      colSize: "File Size",
    },
    analytics: {
      title: "Performance Analytics",
      subtitle: "Measured Cold Unbuffered (direct HDD) vs Warm Windows Standby List throughput & launch I/O telemetry — zero fabricated FPS claims",
      emptyGames: "Register a game in Game Library to run Cold vs Warm storage benchmarks.",
      targetGame: "Target Game",
      sampleCap: "Sample Cap",
      runColdWarm: "Run Cold vs Warm I/O",
      benchmarking: "Benchmarking I/O...",
      measureLaunch: "Measure Launch (10s)",
      observing: "Observing Launch (10s)...",
      latestComparison: "Latest Measured Comparison",
      coldLabel: "Cold Unbuffered (Direct Disk)",
      warmLabel: "Warm Preloaded (Windows Standby List)",
      storedHistory: "Stored Benchmark History",
      runs: "runs",
      emptyHistory: "No benchmark runs recorded yet.",
      colTime: "Time",
      colGame: "Game",
      colCondition: "Condition",
      colDuration: "Duration",
      colRead: "Read",
      colThroughput: "Throughput",
      colPeakDisk: "Peak Disk",
      colFreeRam: "Free RAM",
    },
    logs: {
      title: "Activity Logs",
      subtitle: "Structured SQLite audit trail (bounded to keep memory & disk footprint minimal)",
      allLevels: "All Levels",
      empty: "No log entries recorded.",
    },
    settings: {
      title: "Settings",
      subtitle: "Conservative resource guardrails & telemetry cadence (persisted to SQLite)",
      saveChanges: "Save Changes",
      memPolicyTitle: "Memory & Cache Policy",
      optMode: "Optimization Mode",
      modeConservative: "Conservative (max 15% total RAM)",
      modeBalanced: "Balanced (Recommended — max 25% total RAM)",
      modeAggressive: "Aggressive (max 35% total RAM)",
      maxBudgetPct: "Max Preload Budget (% of usable free RAM)",
      minFreeRam: "Min Free RAM Headroom (MiB)",
      pauseMemLoad: "Pause Preload at Memory Load (%)",
      diskUiTitle: "Disk I/O & UI Efficiency",
      pauseDiskUtil: "Throttle/Pause Disk Utilization (%)",
      chunkSize: "Read Chunk Size (KiB)",
      telemetryInterval: "Telemetry Refresh Interval (ms) — higher uses less CPU/RAM",
      concurrency: "HDD Concurrent Preload Streams",
      autoStopLaunch: "Immediately cancel startup preloading when a registered game process starts",
      enableEtw: "Allow optional ETW kernel file profiling when launched elevated (Administrator)",
      disclaimerTitle: "Disclaimer & Notice of Risk (Use At Your Own Risk)",
      disclaimerBody:
        "HDD Game Accelerator is provided \"AS IS\" without warranty of any kind. It performs read-only sequential reads to warm the Windows Standby List and does not increase GPU/CPU FPS. Avoid repeated benchmarking on aging or overheating HDDs. The creator is not responsible or liable for any hardware wear, bad sectors, crashes, or data loss arising from use of this software.",
    },
  },
  id: {
    nav: {
      dashboard: "Dasbor",
      library: "Daftar Game",
      details: "Detail Game",
      optimization: "Optimasi",
      analytics: "Analitik",
      logs: "Log Aktivitas",
      settings: "Pengaturan",
    },
    sidebar: {
      subtitle: "Akselerator HDD",
      mode: "Mode",
      activeGames: "Game Aktif",
      build: "Versi",
      language: "Bahasa",
    },
    common: {
      cancel: "Batal",
      refresh: "Muat Ulang",
      clear: "Hapus Log",
      save: "Simpan",
      saving: "Menyimpan...",
      saved: "Tersimpan",
      loading: "Memuat...",
      dismiss: "Tutup",
      remove: "Hapus",
      launch: "Jalankan",
      details: "Detail",
      enable: "Aktifkan",
      disable: "Nonaktifkan",
      standardUser: "User Standar",
      elevatedEtw: "Admin (Siap ETW)",
    },
    dashboard: {
      title: "Telemetri Sistem",
      subtitle: "Status RAM Win32, counter PDH PhysicalDisk, dan deteksi penyimpanan multi-sinyal real-time",
      sampling: "Membaca status RAM Windows, counter disk PDH, dan perangkat penyimpanan...",
      scheduler: "Penjadwal",
      physicalRam: "RAM Fisik",
      free: "kosong",
      used: "Terpakai",
      total: "Total",
      safeBudget: "Budget Preload Aman",
      budgetDesc: "Batas dinamis dari RAM bebas dikurangi cadangan OS. Dikelola aman oleh Windows tanpa mengunci RAM.",
      diskActivity: "Aktivitas Disk",
      scopeTitle: "Cakupan Akselerasi",
      hddDrives: "Drive HDD",
      gamesLabel: "Game",
      running: "Berjalan",
      manageLibrary: "Kelola Game →",
      quickWarmTitle: "Pemanasan Cepat:",
      quickWarmDesc: "Siapkan file game HDD ke RAM Standby sebelum bermain",
      warmPrefix: "Preload",
      detectedDrives: "Drive Lokal Terdeteksi",
      ioctlSubtitle: "Inspeksi Win32 IOCTL Seek-Penalty + TRIM + Bus",
      mediaLabel: "Media:",
      forceHdd: "Paksa HDD",
      forceSsd: "Paksa SSD",
    },
    library: {
      title: "Daftar Game",
      subtitle: "Deteksi otomatis dari Steam / Epic / folder kustom — Anda sendiri yang memilih game mana yang dikelola",
      scanSteam: "Scan Steam / Epic",
      scanning: "Memindai...",
      scanFolder: "Scan Folder...",
      manual: "+ Manual",
      closeForm: "Tutup Form",
      detectedHeader: "Game Terdeteksi",
      detectedSub: "Pilih game yang ingin Anda percepat (tidak ada game yang ditambahkan otomatis tanpa izin)",
      addAllHdd: "+ Tambah Semua HDD",
      noDetected: "Tidak ada game ditemukan di lokasi ini. Coba klik Scan Folder... ke direktori game Anda.",
      added: "Terdaftar",
      addBtn: "+ Tambah",
      manualTitle: "Daftarkan Game Secara Manual",
      gameName: "Nama Game *",
      launchArgs: "Argumen Peluncuran (opsional)",
      exePath: "Lokasi Executable (.exe) *",
      browse: "Pilih File...",
      installDir: "Folder Instalasi (opsional — otomatis mengikuti folder .exe)",
      addToLibrary: "Tambahkan ke Daftar",
      emptyTitle: "Belum ada game terdaftar",
      emptyDesc: "Klik Scan Steam / Epic untuk deteksi otomatis, atau Scan Folder... untuk folder game lainnya.",
      paused: "Dijeda",
    },
    details: {
      empty: "Belum ada game terdaftar. Tambahkan game di Daftar Game untuk melihat pemetaan drive, telemetri I/O proses, dan profil file.",
      launchGame: "Jalankan Game",
      storageVolume: "Volume Penyimpanan",
      hddEligible: "Cocok untuk akselerasi HDD Standby List",
      nonHddNote: "Bukan drive HDD (manfaat preload lebih kecil)",
      processStatus: "Status Proses",
      notRunning: "Tidak Berjalan",
      neverLaunched: "Belum pernah dijalankan lewat HGA",
      lastLaunched: "Terakhir dimainkan",
      liveProcessIo: "I/O Proses Langsung",
      waitingProcess: "Menunggu proses game aktif",
      configTitle: "Konfigurasi",
      installDir: "Folder Instalasi",
      saveArgs: "Simpan Argumen",
      profileTitle: "Profil Akses File",
      notProfiled: "Belum diprofilkan — jalankan Scan Aset (Tier-1) untuk mengurutkan file startup",
      scanTier1: "Scan Aset (Tier-1)",
      scanning: "Memindai...",
      revalidate: "Validasi Ulang",
      checking: "Memeriksa...",
      etwCapture: "Rekam ETW (15 dtk)",
      etwAdminOnly: "ETW (Khusus Admin)",
      etwCapturing: "Merekam ETW (15 dtk)...",
      noProfiledFiles: "Belum ada file di profil. Klik Scan Aset untuk memindai folder game tanpa mengubah file apa pun.",
      colRelPath: "Path File Relatif",
      colSize: "Ukuran",
      colScore: "Skor",
      colRange: "Batas Baca",
      colStatus: "Status",
    },
    optimization: {
      title: "Pusat Optimasi",
      subtitle: "Preload berurutan ke Windows Standby List dengan pengaman RAM & kesibukan disk real-time",
      availBudget: "Budget Standby Tersedia",
      memProtection: "Proteksi Memori",
      memProtectionSub: "Berhenti otomatis jika beban RAM mencapai batas kritis",
      diskScheduler: "Status Penjadwal Disk",
      diskSchedulerSub: "Prioritas I/O latar belakang · berhenti otomatis saat game mulai",
      emptyGames: "Daftarkan minimal satu game di Daftar Game sebelum menjalankan preload.",
      targetGame: "Pilih Game Terdaftar",
      previewPlan: "Lihat Rencana",
      cancelPreload: "Batalkan Preload",
      startPreload: "Mulai Preload",
      preparing: "Menyiapkan...",
      resetLedger: "Reset Catatan",
      planHeader: "Rencana File Kandidat Preload",
      pausedMemMsg: "Preload dijeda oleh proteksi memori (budget aman 0 B).",
      allFreshMsg: "Semua file kandidat sudah dipreload pada sesi ini. Klik Reset Catatan jika ingin memanaskan ulang.",
      noCandidatesMsg: "Tidak ada file kandidat tersedia.",
      colFile: "File Kandidat",
      colScore: "Skor",
      colWindow: "Target Baca",
      colSize: "Ukuran File",
    },
    analytics: {
      title: "Analitik Performa",
      subtitle: "Perbandingan nyata baca Cold Unbuffered (langsung HDD) vs Warm Standby List & telemetri peluncuran — tanpa klaim FPS palsu",
      emptyGames: "Daftarkan game di Daftar Game untuk menjalankan benchmark Cold vs Warm.",
      targetGame: "Game Target",
      sampleCap: "Batas Sampel",
      runColdWarm: "Uji Cold vs Warm I/O",
      benchmarking: "Menguji I/O...",
      measureLaunch: "Ukur Launch (10 dtk)",
      observing: "Mengamati Launch (10 dtk)...",
      latestComparison: "Perbandingan Pengukuran Terbaru",
      coldLabel: "Cold Unbuffered (Langsung Disk HDD)",
      warmLabel: "Warm Preloaded (Windows Standby List)",
      storedHistory: "Riwayat Benchmark Tersimpan",
      runs: "pengujian",
      emptyHistory: "Belum ada riwayat benchmark tercatat.",
      colTime: "Waktu",
      colGame: "Game",
      colCondition: "Kondisi",
      colDuration: "Durasi",
      colRead: "Dibaca",
      colThroughput: "Kecepatan",
      colPeakDisk: "Puncak Disk",
      colFreeRam: "RAM Bebas",
    },
    logs: {
      title: "Log Aktivitas",
      subtitle: "Catatan audit terstruktur SQLite (dibatasi otomatis agar hemat RAM & disk)",
      allLevels: "Semua Level",
      empty: "Belum ada catatan aktivitas.",
    },
    settings: {
      title: "Pengaturan",
      subtitle: "Pengaman sumber daya konservatif & interval telemetri (tersimpan di SQLite)",
      saveChanges: "Simpan Perubahan",
      memPolicyTitle: "Kebijakan Memori & Cache",
      optMode: "Mode Optimasi",
      modeConservative: "Konservatif (maks 15% total RAM)",
      modeBalanced: "Seimbang / Balanced (Rekomendasi — maks 25% total RAM)",
      modeAggressive: "Agresif (maks 35% total RAM)",
      maxBudgetPct: "Batas Budget Preload (% dari RAM bebas layak pakai)",
      minFreeRam: "Cadangan Minimum RAM Bebas (MiB)",
      pauseMemLoad: "Hentikan Preload pada Beban RAM (%)",
      diskUiTitle: "Disk I/O & Efisiensi UI",
      pauseDiskUtil: "Pelankan/Jeda Saat Aktivitas Disk (%)",
      chunkSize: "Ukuran Chunk Baca (KiB)",
      telemetryInterval: "Interval Refresh Telemetri (ms) — lebih besar lebih hemat CPU/RAM",
      concurrency: "Jumlah Stream Preload HDD",
      autoStopLaunch: "Langsung hentikan preload saat proses game terdaftar mulai berjalan",
      enableEtw: "Izinkan profiling kernel ETW opsional saat aplikasi dijalankan sebagai Administrator",
      disclaimerTitle: "Disclaimer & Peringatan Risiko (Tanggung Jawab Pengguna)",
      disclaimerBody:
        "HDD Game Accelerator disediakan apa adanya (\"AS IS\") tanpa garansi apa pun. Aplikasi ini hanya membaca file secara berurutan (read-only) untuk mengisi Windows Standby List dan tidak menaikkan FPS GPU/CPU. Hindari benchmark berulang pada HDD tua atau panas. Creator/pengembang tidak bertanggung jawab atas keausan hardware, bad sector, crash, atau kehilangan data apa pun.",
    },
  },
};

export function loadSavedLang(): Lang {
  try {
    const saved = window.localStorage.getItem("hga_lang");
    if (saved === "en" || saved === "id") return saved;
  } catch {
    // Ignore storage restriction
  }
  return navigator.language.toLowerCase().startsWith("id") ? "id" : "en";
}

export function saveLang(lang: Lang) {
  try {
    window.localStorage.setItem("hga_lang", lang);
  } catch {
    // Ignore storage restriction
  }
}
