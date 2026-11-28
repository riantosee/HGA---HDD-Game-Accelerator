use std::sync::atomic::AtomicBool;
use std::time::Duration;

use hga_core::{AppSettings, LogLevel, MediaKind};
use hga_engine::HgaEngine;
use hga_windows::{read_file_sequential_cached, read_file_unbuffered_cold, BackgroundIoGuard};

#[test]
fn foundation_end_to_end_real_windows_apis_and_sqlite() {
    let temp_dir = std::env::temp_dir().join(format!("hga_phase1_test_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&temp_dir);
    let db_path = temp_dir.join("hga_test.db");

    {
        let engine = HgaEngine::open(&db_path).expect("open sqlite engine");

        // 1. Verify real Windows memory & storage detection
        let snap1 = engine.get_system_snapshot().expect("snapshot 1");
        assert!(snap1.memory.total_phys_bytes > 512 * 1024 * 1024);
        assert!(snap1.memory.avail_phys_bytes > 0);
        assert!(!snap1.drives.is_empty());

        for d in &snap1.drives {
            println!(
                "Drive {}:\\ [{}] model='{}' bus={} seek_penalty={:?} trim={:?} detected={:?} effective={:?}",
                d.drive_letter,
                d.filesystem,
                d.model,
                d.bus_type,
                d.incurs_seek_penalty,
                d.trim_enabled,
                d.detected_media,
                d.effective_media
            );
        }

        // 2. Second PDH sample after short interval
        std::thread::sleep(Duration::from_millis(250));
        let snap2 = engine.get_system_snapshot().expect("snapshot 2");
        assert!(snap2.total_disk.disk_time_pct >= 0.0 && snap2.total_disk.disk_time_pct <= 100.0);

        // 3. Verify SQLite settings & drive override persistence
        let mut settings = AppSettings::default();
        settings.min_free_ram_mb = 2048;
        let saved = engine.update_settings(settings).expect("save settings");
        assert_eq!(saved.min_free_ram_mb, 2048);

        let first_letter = snap1.drives[0].drive_letter.clone();
        let drives_after = engine
            .set_drive_override(&first_letter, Some(MediaKind::Hdd))
            .expect("override drive");
        let overridden = drives_after
            .iter()
            .find(|d| d.drive_letter == first_letter)
            .unwrap();
        assert_eq!(overridden.effective_media, MediaKind::Hdd);

        // Reset override back to auto
        let _ = engine
            .set_drive_override(&first_letter, None)
            .expect("clear override");

        // 4. Verify structured activity logging
        engine.log(LogLevel::Info, "integration", "Phase 1 verification ok");
        let logs = engine.list_logs(20).expect("list logs");
        assert!(logs.iter().any(|l| l.message == "Phase 1 verification ok"));
    }

    // 5. Re-open SQLite DB to verify durability across restarts
    {
        let engine = HgaEngine::open(&db_path).expect("reopen sqlite engine");
        let loaded = engine.get_settings().expect("load persisted settings");
        assert_eq!(loaded.min_free_ram_mb, 2048);
    }

    // 6. Verify real Win32 sequential cached read + unbuffered cold read + background priority guard
    let sample_file = temp_dir.join("sample_io.bin");
    let payload = vec![0x5Au8; 1024 * 1024]; // 1 MiB (4096-byte aligned)
    std::fs::write(&sample_file, &payload).expect("write test file");

    let cancel = AtomicBool::new(false);
    let _bg = BackgroundIoGuard::enter();

    let cold_bytes = read_file_unbuffered_cold(&sample_file, None, 256 * 1024, &cancel)
        .expect("unbuffered cold read");
    assert_eq!(cold_bytes, payload.len() as u64);

    let mut chunks = 0usize;
    let warm_bytes =
        read_file_sequential_cached(&sample_file, 0, None, 256 * 1024, &cancel, |_| {
            chunks += 1;
            Ok(())
        })
        .expect("sequential cached read");
    assert_eq!(warm_bytes, payload.len() as u64);
    assert_eq!(chunks, 4);

    let _ = std::fs::remove_dir_all(&temp_dir);
}
