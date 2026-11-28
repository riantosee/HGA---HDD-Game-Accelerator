use hga_core::RegisterGameRequest;
use hga_engine::HgaEngine;

#[test]
fn game_registration_validation_and_real_launch_tracking() {
    let engine = HgaEngine::open_in_memory().expect("open in-memory engine");

    // 1. Reject invalid / non-existent executable
    let bad = engine.register_game(RegisterGameRequest {
        name: "Missing".into(),
        exe_path: r"C:\does_not_exist_hga_test.exe".into(),
        install_dir: None,
        launch_args: None,
    });
    assert!(bad.is_err());

    // 2. Register a real standard Windows CLI executable (whoami.exe / ping.exe — exits cleanly, no GUI)
    let ping_exe = r"C:\Windows\System32\PING.EXE";
    let game = engine
        .register_game(RegisterGameRequest {
            name: "Ping Probe Test".into(),
            exe_path: ping_exe.into(),
            install_dir: None,
            launch_args: Some("127.0.0.1 -n 2".into()),
        })
        .expect("register real windows exe");

    assert_eq!(game.drive_letter, "C");
    assert!(game.enabled);
    assert_eq!(game.launch_args, "127.0.0.1 -n 2");

    // 3. Duplicate exe_path must be rejected by UNIQUE constraint
    let dup = engine.register_game(RegisterGameRequest {
        name: "Duplicate".into(),
        exe_path: ping_exe.into(),
        install_dir: None,
        launch_args: None,
    });
    assert!(dup.is_err());

    // 4. Toggle enabled & update launch args
    let disabled = engine.set_game_enabled(&game.id, false).expect("disable");
    assert!(!disabled.enabled);
    let updated = engine
        .update_game_launch_args(&game.id, "127.0.0.1 -n 2".into())
        .expect("update args");
    assert_eq!(updated.launch_args, "127.0.0.1 -n 2");

    // 5. Real launch & PID + Win32 telemetry verification
    let launched = engine.launch_game(&game.id).expect("launch process");
    assert!(launched.pid > 0);

    let running = engine.list_running_games().expect("list running");
    assert!(
        running.iter().any(|r| r.game_id == game.id && r.pid == launched.pid),
        "Expected launched process PID {} to be tracked while alive",
        launched.pid
    );

    let reloaded = engine.get_game(&game.id).expect("reload game");
    assert!(reloaded.last_played_at.is_some());

    // 6. Removal works cleanly
    engine.remove_game(&game.id).expect("remove game");
    assert!(engine.list_games().unwrap().is_empty());
}
