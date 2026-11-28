use hga_engine::HgaEngine;

#[test]
fn discovers_real_steam_libraries_and_custom_folder() {
    let engine = HgaEngine::open_in_memory().unwrap();
    let detected = engine.discover_games().unwrap();
    for g in &detected {
        println!(
            "Detected [{:?}] '{}' ({}:\\ {:?}) app_id={:?} -> {}",
            g.source, g.name, g.drive_letter, g.effective_media, g.steam_app_id, g.exe_path
        );
    }
    // Verify custom folder scan on a temporary synthetic game folder
    let tmp = std::env::temp_dir().join(format!("hga_folder_scan_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let game_dir = tmp.join("Resident Evil 3");
    std::fs::create_dir_all(&game_dir).unwrap();
    std::fs::write(game_dir.join("re3.exe"), vec![0x4Du8; 2 * 1024 * 1024]).unwrap();
    std::fs::write(game_dir.join("CrashReport.exe"), vec![0x4Du8; 3 * 1024 * 1024]).unwrap();

    let scanned = engine
        .scan_games_folder(&tmp.to_string_lossy())
        .unwrap();
    assert_eq!(scanned.len(), 1);
    assert_eq!(scanned[0].name, "Resident Evil 3");
    assert!(scanned[0].exe_path.ends_with("re3.exe"));

    let _ = std::fs::remove_dir_all(&tmp);
}
