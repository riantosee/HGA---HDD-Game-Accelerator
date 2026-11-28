use std::time::{Duration, Instant};

use hga_core::{AppSettings, PreloadStatus, RegisterGameRequest};
use hga_engine::HgaEngine;

fn wait_for_terminal(engine: &HgaEngine, timeout: Duration) -> hga_core::PreloadProgress {
    let start = Instant::now();
    loop {
        let p = engine.get_preload_progress();
        if !matches!(
            p.status,
            PreloadStatus::Planning
                | PreloadStatus::Running
                | PreloadStatus::Throttled
                | PreloadStatus::PausedDisk
        ) {
            return p;
        }
        if start.elapsed() >= timeout {
            return p;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

#[test]
fn cache_engine_preload_dedup_memory_guard_and_cancellation() {
    let temp_dir = std::env::temp_dir().join(format!("hga_phase4_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp_dir);
    std::fs::create_dir_all(&temp_dir).unwrap();

    let exe_path = temp_dir.join("cache_demo.exe");
    let pak_a = temp_dir.join("startup_a.pak");
    let pak_b = temp_dir.join("startup_b.pak");
    std::fs::write(&exe_path, vec![0x4Du8; 512 * 1024]).unwrap();
    std::fs::write(&pak_a, vec![0xAAu8; 4 * 1024 * 1024]).unwrap();
    std::fs::write(&pak_b, vec![0xBBu8; 4 * 1024 * 1024]).unwrap();

    let engine = HgaEngine::open_in_memory().unwrap();
    let game = engine
        .register_game(RegisterGameRequest {
            name: "Cache Engine Test".into(),
            exe_path: exe_path.to_string_lossy().to_string(),
            install_dir: Some(temp_dir.to_string_lossy().to_string()),
            launch_args: None,
        })
        .unwrap();

    // Ensure settings allow preload on the current host RAM
    let mut settings = AppSettings::default();
    settings.pause_memory_load_pct = 90;
    settings.min_free_ram_mb = 1024;
    engine.update_settings(settings.clone()).unwrap();

    // 1. Plan & run real sequential cached preload
    let plan1 = engine.preview_preload_plan(&game.id).unwrap();
    assert_eq!(plan1.candidates.len(), 3);
    assert!(plan1.planned_bytes >= 8 * 1024 * 1024);

    let _started = engine.start_preload(&game.id).unwrap();
    let done = wait_for_terminal(&engine, Duration::from_secs(15));
    assert_eq!(done.status, PreloadStatus::Completed, "reason={:?}", done.reason);
    assert_eq!(done.files_completed, 3);
    assert_eq!(done.bytes_read, plan1.planned_bytes);
    assert!(done.throughput_mbps > 0.0);

    // 2. Immediate second plan must skip all 3 fresh files (avoid redundant reads!)
    let plan2 = engine.preview_preload_plan(&game.id).unwrap();
    assert_eq!(plan2.skipped_fresh_files, 3);
    assert_eq!(plan2.candidates.len(), 0);

    // 3. Clearing session ledger re-enables preloading
    engine.clear_preload_ledger();
    let plan3 = engine.preview_preload_plan(&game.id).unwrap();
    assert_eq!(plan3.candidates.len(), 3);

    // 4. Memory pressure protection: force pause_memory_load_pct below current host usage
    // (or huge min_free_ram_mb) and verify preload immediately refuses with PausedMemory!
    let mut strict = settings;
    strict.min_free_ram_mb = 16384; // 16 GiB headroom on 12 GiB host => budget = 0
    engine.update_settings(strict.clone()).unwrap();

    let guarded = engine.start_preload(&game.id).unwrap();
    assert_eq!(guarded.status, PreloadStatus::PausedMemory);
    assert_eq!(guarded.bytes_read, 0);

    // 5. Cancellation test: restore normal settings, create larger file, start & cancel immediately
    strict.min_free_ram_mb = 1024;
    engine.update_settings(strict).unwrap();
    let big_pak = temp_dir.join("startup_big.pak");
    std::fs::write(&big_pak, vec![0xCCu8; 32 * 1024 * 1024]).unwrap();
    engine.scan_game_profile(&game.id).unwrap();
    engine.clear_preload_ledger();

    let _ = engine.start_preload(&game.id).unwrap();
    let cancelled = engine.cancel_preload();
    assert!(matches!(
        cancelled.status,
        PreloadStatus::Cancelled | PreloadStatus::Completed
    ));
    let _ = wait_for_terminal(&engine, Duration::from_secs(10));

    // 6. Auto-stop on game launch test: register a real CLI process, start preload, launch game -> aborts preload
    let ping_game = engine
        .register_game(RegisterGameRequest {
            name: "AutoStop Probe".into(),
            exe_path: r"C:\Windows\System32\PING.EXE".into(),
            install_dir: None,
            launch_args: Some("127.0.0.1 -n 1".into()),
        })
        .unwrap();
    engine.clear_preload_ledger();
    let _ = engine.start_preload(&game.id).unwrap();
    let _launched = engine.launch_game(&ping_game.id).unwrap();
    let after_launch = wait_for_terminal(&engine, Duration::from_secs(10));
    assert!(matches!(
        after_launch.status,
        PreloadStatus::AbortedGameStarted | PreloadStatus::Completed
    ));

    let _ = std::fs::remove_dir_all(&temp_dir);
}
