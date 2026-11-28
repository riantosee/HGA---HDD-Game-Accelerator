use hga_core::{BenchmarkMode, CacheCondition, RegisterGameRequest};
use hga_engine::HgaEngine;

#[test]
fn storage_cold_vs_warm_benchmark_and_sqlite_history() {
    let temp_dir = std::env::temp_dir().join(format!("hga_phase5_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp_dir);
    std::fs::create_dir_all(&temp_dir).unwrap();

    let exe_path = temp_dir.join("bench_game.exe");
    let pak_path = temp_dir.join("startup_data.pak");
    std::fs::write(&exe_path, vec![0x4Du8; 1024 * 1024]).unwrap(); // 1 MiB
    std::fs::write(&pak_path, vec![0xEEu8; 8 * 1024 * 1024]).unwrap(); // 8 MiB

    let engine = HgaEngine::open_in_memory().unwrap();
    let game = engine
        .register_game(RegisterGameRequest {
            name: "Benchmark Game".into(),
            exe_path: exe_path.to_string_lossy().to_string(),
            install_dir: Some(temp_dir.to_string_lossy().to_string()),
            launch_args: None,
        })
        .unwrap();

    // Run real Cold Unbuffered vs Warm Preloaded I/O microbenchmark
    let cmp = engine.run_storage_benchmark(&game.id, 16).unwrap();
    println!(
        "Measured Cold={}ms ({:.1} MB/s) vs Warm={}ms ({:.1} MB/s) => {:.2}x",
        cmp.cold.duration_ms,
        cmp.cold.throughput_mbps,
        cmp.warm.duration_ms,
        cmp.warm.throughput_mbps,
        cmp.speedup_ratio
    );

    assert_eq!(cmp.cold.mode, BenchmarkMode::StorageMicro);
    assert_eq!(cmp.cold.cache_condition, CacheCondition::ColdUnbuffered);
    assert_eq!(cmp.warm.cache_condition, CacheCondition::WarmPreloaded);
    assert_eq!(cmp.cold.bytes_read, 9 * 1024 * 1024);
    assert_eq!(cmp.warm.bytes_read, 9 * 1024 * 1024);
    assert!(cmp.cold.throughput_mbps > 0.0);
    assert!(cmp.warm.throughput_mbps > 0.0);
    assert!(cmp.cold.avail_ram_before_mb > 0);
    assert!(cmp.warm.avail_ram_after_mb > 0);

    // Verify SQLite persistence
    let history = engine.list_benchmarks(Some(&game.id), 20).unwrap();
    assert_eq!(history.len(), 2);

    let _ = std::fs::remove_dir_all(&temp_dir);
}
