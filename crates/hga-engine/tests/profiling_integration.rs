use hga_core::{HgaError, ProfileSourceTier, RegisterGameRequest};
use hga_engine::HgaEngine;

#[test]
fn tier1_profiling_revalidation_and_etw_elevation_gate() {
    let temp_dir = std::env::temp_dir().join(format!("hga_phase3_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp_dir);
    std::fs::create_dir_all(temp_dir.join("content")).unwrap();
    std::fs::create_dir_all(temp_dir.join("_CommonRedist")).unwrap();

    let exe_path = temp_dir.join("demo_game.exe");
    let dll_path = temp_dir.join("render_core.dll");
    let pak_path = temp_dir.join("content").join("startup_common.pak");
    let log_path = temp_dir.join("crash.log");
    let redist_path = temp_dir.join("_CommonRedist").join("vcredist.exe");

    std::fs::write(&exe_path, vec![0x4Du8; 128 * 1024]).unwrap();
    std::fs::write(&dll_path, vec![0x90u8; 64 * 1024]).unwrap();
    std::fs::write(&pak_path, vec![0xABu8; 256 * 1024]).unwrap();
    std::fs::write(&log_path, vec![0x20u8; 32 * 1024]).unwrap();
    std::fs::write(&redist_path, vec![0x00u8; 64 * 1024]).unwrap();

    let engine = HgaEngine::open_in_memory().unwrap();
    let game = engine
        .register_game(RegisterGameRequest {
            name: "Demo Profiling Game".into(),
            exe_path: exe_path.to_string_lossy().to_string(),
            install_dir: Some(temp_dir.to_string_lossy().to_string()),
            launch_args: None,
        })
        .unwrap();

    // 1. Run Tier-1 asset discovery
    let summary = engine.scan_game_profile(&game.id).unwrap();
    assert_eq!(summary.source_tier, ProfileSourceTier::Heuristic);
    assert_eq!(summary.valid_files, 3, "Expected exe + dll + startup pak only");

    let detail = engine.get_game_profile(&game.id, 50).unwrap();
    assert_eq!(detail.files.len(), 3);
    assert!(detail.files[0].file_path.ends_with("demo_game.exe"));
    assert!(!detail.files.iter().any(|f| f.file_path.contains("crash.log")));
    assert!(!detail.files.iter().any(|f| f.file_path.contains("vcredist")));

    // 2. Modify one file & delete another, then revalidate
    std::fs::write(&pak_path, vec![0xCDu8; 384 * 1024]).unwrap();
    std::fs::remove_file(&dll_path).unwrap();

    let report = engine.revalidate_game_profile(&game.id).unwrap();
    assert_eq!(report.checked, 3);
    assert_eq!(report.valid, 2);
    assert_eq!(report.updated, 1);
    assert_eq!(report.invalidated, 1);

    // 3. In standard-user mode, Tier-2 ETW must honestly return ElevationRequired
    if !hga_windows::is_process_elevated() {
        let etw_err = engine.run_etw_profile(&game.id, 5).unwrap_err();
        assert!(matches!(etw_err, HgaError::ElevationRequired(_)));
    }

    let _ = std::fs::remove_dir_all(&temp_dir);
}
