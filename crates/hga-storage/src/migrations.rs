use rusqlite::Connection;
use hga_core::{HgaError, Result};

const MIGRATIONS: &[(i32, &str)] = &[
    (
        1,
        r#"
        CREATE TABLE IF NOT EXISTS settings (
            key TEXT PRIMARY KEY,
            value_json TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS drive_overrides (
            drive_letter TEXT PRIMARY KEY,
            media_kind TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS games (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            exe_path TEXT NOT NULL UNIQUE,
            install_dir TEXT NOT NULL,
            drive_letter TEXT NOT NULL,
            effective_media TEXT NOT NULL,
            launch_args TEXT NOT NULL DEFAULT '',
            enabled INTEGER NOT NULL DEFAULT 1,
            last_played_at TEXT,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS game_profiles (
            game_id TEXT PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
            source_tier TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS profile_files (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            game_id TEXT NOT NULL REFERENCES games(id) ON DELETE CASCADE,
            file_path TEXT NOT NULL,
            file_size INTEGER NOT NULL,
            mtime_unix INTEGER NOT NULL,
            access_count INTEGER NOT NULL DEFAULT 1,
            startup_score REAL NOT NULL DEFAULT 0.0,
            etw_offset_bytes INTEGER,
            etw_read_bytes INTEGER,
            is_valid INTEGER NOT NULL DEFAULT 1,
            last_seen_at TEXT NOT NULL,
            UNIQUE(game_id, file_path)
        );
        CREATE INDEX IF NOT EXISTS idx_profile_files_game_score
            ON profile_files(game_id, is_valid, startup_score DESC);

        CREATE TABLE IF NOT EXISTS benchmark_runs (
            id TEXT PRIMARY KEY,
            game_id TEXT NOT NULL REFERENCES games(id) ON DELETE CASCADE,
            game_name TEXT NOT NULL,
            mode TEXT NOT NULL,
            cache_condition TEXT NOT NULL,
            duration_ms INTEGER NOT NULL,
            bytes_read INTEGER NOT NULL,
            throughput_mbps REAL NOT NULL,
            peak_disk_util_pct REAL NOT NULL,
            avg_read_latency_ms REAL NOT NULL,
            avail_ram_before_mb INTEGER NOT NULL,
            avail_ram_after_mb INTEGER NOT NULL,
            files_tested INTEGER NOT NULL,
            notes TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_benchmark_runs_game_created
            ON benchmark_runs(game_id, created_at DESC);

        CREATE TABLE IF NOT EXISTS activity_logs (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            timestamp TEXT NOT NULL,
            level TEXT NOT NULL,
            module TEXT NOT NULL,
            message TEXT NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_activity_logs_id ON activity_logs(id DESC);
        "#,
    ),
];

pub fn run_migrations(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "PRAGMA journal_mode=WAL;
         PRAGMA foreign_keys=ON;
         PRAGMA synchronous=NORMAL;
         CREATE TABLE IF NOT EXISTS schema_migrations (
             version INTEGER PRIMARY KEY,
             applied_at TEXT NOT NULL
         );",
    )
    .map_err(|e| HgaError::Database(e.to_string()))?;

    let current: i32 = conn
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |row| row.get(0),
        )
        .map_err(|e| HgaError::Database(e.to_string()))?;

    for (version, sql) in MIGRATIONS {
        if *version > current {
            conn.execute_batch(sql)
                .map_err(|e| HgaError::Database(format!("Migration v{version} failed: {e}")))?;
            conn.execute(
                "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
                rusqlite::params![version, chrono::Utc::now().to_rfc3339()],
            )
            .map_err(|e| HgaError::Database(e.to_string()))?;
        }
    }

    Ok(())
}
