pub mod migrations;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use chrono::Utc;
use hga_core::{
    sanitize_settings, ActivityLogEntry, AppSettings, BenchmarkMode, BenchmarkRun, CacheCondition,
    GameEntry, GameProfileSummary, HgaError, LogLevel, MediaKind, ProfileFileEntry,
    ProfileSourceTier, Result,
};
use rusqlite::{params, Connection, OptionalExtension};

const MAX_ACTIVITY_LOGS: i64 = 2000;

pub struct Storage {
    conn: Mutex<Connection>,
    path: PathBuf,
}

impl Storage {
    pub fn open<P: AsRef<Path>>(path: P) -> Result<Self> {
        let path_buf = path.as_ref().to_path_buf();
        if let Some(parent) = path_buf.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let conn =
            Connection::open(&path_buf).map_err(|e| HgaError::Database(e.to_string()))?;
        migrations::run_migrations(&conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
            path: path_buf,
        })
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory().map_err(|e| HgaError::Database(e.to_string()))?;
        migrations::run_migrations(&conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
            path: PathBuf::from(":memory:"),
        })
    }

    pub fn db_path(&self) -> &Path {
        &self.path
    }

    fn lock_conn(&self) -> Result<std::sync::MutexGuard<'_, Connection>> {
        self.conn
            .lock()
            .map_err(|_| HgaError::Internal("Storage mutex poisoned".into()))
    }

    // --- Settings ---

    pub fn get_settings(&self) -> Result<AppSettings> {
        let conn = self.lock_conn()?;
        let raw: Option<String> = conn
            .query_row(
                "SELECT value_json FROM settings WHERE key = 'app_settings'",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| HgaError::Database(e.to_string()))?;

        match raw {
            Some(json) => {
                let parsed: AppSettings = serde_json::from_str(&json)
                    .map_err(|e| HgaError::Database(format!("Corrupt settings JSON: {e}")))?;
                Ok(sanitize_settings(parsed))
            }
            None => Ok(AppSettings::default()),
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<AppSettings> {
        let clean = sanitize_settings(settings.clone());
        let json =
            serde_json::to_string(&clean).map_err(|e| HgaError::Internal(e.to_string()))?;
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO settings (key, value_json, updated_at)
             VALUES ('app_settings', ?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
            params![json, Utc::now().to_rfc3339()],
        )
        .map_err(|e| HgaError::Database(e.to_string()))?;
        Ok(clean)
    }

    // --- Drive Overrides ---

    pub fn get_drive_overrides(&self) -> Result<HashMap<String, MediaKind>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare("SELECT drive_letter, media_kind FROM drive_overrides")
            .map_err(|e| HgaError::Database(e.to_string()))?;
        let rows = stmt
            .query_map([], |row| {
                let letter: String = row.get(0)?;
                let kind: String = row.get(1)?;
                Ok((letter, MediaKind::from_str_lossy(&kind)))
            })
            .map_err(|e| HgaError::Database(e.to_string()))?;

        let mut map = HashMap::new();
        for item in rows {
            let (k, v) = item.map_err(|e| HgaError::Database(e.to_string()))?;
            map.insert(k, v);
        }
        Ok(map)
    }

    pub fn set_drive_override(
        &self,
        drive_letter: &str,
        media_kind: Option<MediaKind>,
    ) -> Result<()> {
        let letter = drive_letter
            .trim()
            .trim_end_matches([':', '\\'])
            .to_ascii_uppercase();
        if letter.len() != 1 {
            return Err(HgaError::Validation(format!(
                "Invalid drive letter: {drive_letter}"
            )));
        }
        let conn = self.lock_conn()?;
        match media_kind {
            Some(kind) => {
                conn.execute(
                    "INSERT INTO drive_overrides (drive_letter, media_kind, updated_at)
                     VALUES (?1, ?2, ?3)
                     ON CONFLICT(drive_letter) DO UPDATE SET media_kind = excluded.media_kind, updated_at = excluded.updated_at",
                    params![letter, kind.as_str(), Utc::now().to_rfc3339()],
                )
                .map_err(|e| HgaError::Database(e.to_string()))?;
            }
            None => {
                conn.execute(
                    "DELETE FROM drive_overrides WHERE drive_letter = ?1",
                    params![letter],
                )
                .map_err(|e| HgaError::Database(e.to_string()))?;
            }
        }
        Ok(())
    }

    // --- Games ---

    pub fn insert_game(&self, game: &GameEntry) -> Result<()> {
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO games
             (id, name, exe_path, install_dir, drive_letter, effective_media, launch_args, enabled, last_played_at, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                game.id,
                game.name,
                game.exe_path,
                game.install_dir,
                game.drive_letter,
                game.effective_media.as_str(),
                game.launch_args,
                if game.enabled { 1 } else { 0 },
                game.last_played_at,
                game.created_at,
                game.updated_at
            ],
        )
        .map_err(|e| HgaError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn list_games(&self) -> Result<Vec<GameEntry>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, name, exe_path, install_dir, drive_letter, effective_media, launch_args, enabled, last_played_at, created_at, updated_at
                 FROM games ORDER BY name COLLATE NOCASE ASC",
            )
            .map_err(|e| HgaError::Database(e.to_string()))?;
        let rows = stmt
            .query_map([], |row| {
                let media_str: String = row.get(5)?;
                Ok(GameEntry {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    exe_path: row.get(2)?,
                    install_dir: row.get(3)?,
                    drive_letter: row.get(4)?,
                    effective_media: MediaKind::from_str_lossy(&media_str),
                    launch_args: row.get(6)?,
                    enabled: row.get::<_, i32>(7)? != 0,
                    last_played_at: row.get(8)?,
                    created_at: row.get(9)?,
                    updated_at: row.get(10)?,
                })
            })
            .map_err(|e| HgaError::Database(e.to_string()))?;

        let mut list = Vec::new();
        for r in rows {
            list.push(r.map_err(|e| HgaError::Database(e.to_string()))?);
        }
        Ok(list)
    }

    pub fn get_game(&self, id: &str) -> Result<Option<GameEntry>> {
        let conn = self.lock_conn()?;
        conn.query_row(
            "SELECT id, name, exe_path, install_dir, drive_letter, effective_media, launch_args, enabled, last_played_at, created_at, updated_at
             FROM games WHERE id = ?1",
            params![id],
            |row| {
                let media_str: String = row.get(5)?;
                Ok(GameEntry {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    exe_path: row.get(2)?,
                    install_dir: row.get(3)?,
                    drive_letter: row.get(4)?,
                    effective_media: MediaKind::from_str_lossy(&media_str),
                    launch_args: row.get(6)?,
                    enabled: row.get::<_, i32>(7)? != 0,
                    last_played_at: row.get(8)?,
                    created_at: row.get(9)?,
                    updated_at: row.get(10)?,
                })
            },
        )
        .optional()
        .map_err(|e| HgaError::Database(e.to_string()))
    }

    pub fn update_game_enabled(&self, id: &str, enabled: bool) -> Result<()> {
        let conn = self.lock_conn()?;
        let affected = conn
            .execute(
                "UPDATE games SET enabled = ?1, updated_at = ?2 WHERE id = ?3",
                params![if enabled { 1 } else { 0 }, Utc::now().to_rfc3339(), id],
            )
            .map_err(|e| HgaError::Database(e.to_string()))?;
        if affected == 0 {
            return Err(HgaError::NotFound(format!("Game {id}")));
        }
        Ok(())
    }

    pub fn update_game_launch_args(&self, id: &str, launch_args: &str) -> Result<()> {
        let conn = self.lock_conn()?;
        let affected = conn
            .execute(
                "UPDATE games SET launch_args = ?1, updated_at = ?2 WHERE id = ?3",
                params![launch_args, Utc::now().to_rfc3339(), id],
            )
            .map_err(|e| HgaError::Database(e.to_string()))?;
        if affected == 0 {
            return Err(HgaError::NotFound(format!("Game {id}")));
        }
        Ok(())
    }

    pub fn update_game_last_played(&self, id: &str) -> Result<()> {
        let now = Utc::now().to_rfc3339();
        let conn = self.lock_conn()?;
        conn.execute(
            "UPDATE games SET last_played_at = ?1, updated_at = ?1 WHERE id = ?2",
            params![now, id],
        )
        .map_err(|e| HgaError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn update_game_media_for_drive(&self, drive_letter: &str, media: MediaKind) -> Result<()> {
        let conn = self.lock_conn()?;
        conn.execute(
            "UPDATE games SET effective_media = ?1, updated_at = ?2 WHERE UPPER(drive_letter) = UPPER(?3)",
            params![media.as_str(), Utc::now().to_rfc3339(), drive_letter],
        )
        .map_err(|e| HgaError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn delete_game(&self, id: &str) -> Result<()> {
        let conn = self.lock_conn()?;
        let affected = conn
            .execute("DELETE FROM games WHERE id = ?1", params![id])
            .map_err(|e| HgaError::Database(e.to_string()))?;
        if affected == 0 {
            return Err(HgaError::NotFound(format!("Game {id}")));
        }
        Ok(())
    }

    // --- Game Profiles ---

    pub fn upsert_profile_files(
        &self,
        game_id: &str,
        tier: ProfileSourceTier,
        entries: &[ProfileFileEntry],
    ) -> Result<()> {
        let now = Utc::now().to_rfc3339();
        let mut conn = self.lock_conn()?;
        let tx = conn
            .transaction()
            .map_err(|e| HgaError::Database(e.to_string()))?;

        tx.execute(
            "INSERT INTO game_profiles (game_id, source_tier, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(game_id) DO UPDATE SET source_tier = excluded.source_tier, updated_at = excluded.updated_at",
            params![game_id, tier.as_str(), now],
        )
        .map_err(|e| HgaError::Database(e.to_string()))?;

        {
            let mut stmt = tx
                .prepare(
                    "INSERT INTO profile_files
                     (game_id, file_path, file_size, mtime_unix, access_count, startup_score, etw_offset_bytes, etw_read_bytes, is_valid, last_seen_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                     ON CONFLICT(game_id, file_path) DO UPDATE SET
                        file_size = excluded.file_size,
                        mtime_unix = excluded.mtime_unix,
                        access_count = MAX(profile_files.access_count, excluded.access_count),
                        startup_score = MAX(profile_files.startup_score, excluded.startup_score),
                        etw_offset_bytes = COALESCE(excluded.etw_offset_bytes, profile_files.etw_offset_bytes),
                        etw_read_bytes = COALESCE(excluded.etw_read_bytes, profile_files.etw_read_bytes),
                        is_valid = excluded.is_valid,
                        last_seen_at = excluded.last_seen_at",
                )
                .map_err(|e| HgaError::Database(e.to_string()))?;

            for e in entries {
                stmt.execute(params![
                    game_id,
                    e.file_path,
                    e.file_size as i64,
                    e.mtime_unix,
                    e.access_count as i64,
                    e.startup_score,
                    e.etw_offset_bytes.map(|v| v as i64),
                    e.etw_read_bytes.map(|v| v as i64),
                    if e.is_valid { 1 } else { 0 },
                    if e.last_seen_at.is_empty() {
                        &now
                    } else {
                        &e.last_seen_at
                    },
                ])
                .map_err(|err| HgaError::Database(err.to_string()))?;
            }
        }

        tx.commit().map_err(|e| HgaError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn set_profile_file_validity(&self, id: i64, is_valid: bool, new_size: u64, new_mtime: i64) -> Result<()> {
        let conn = self.lock_conn()?;
        conn.execute(
            "UPDATE profile_files SET is_valid = ?1, file_size = ?2, mtime_unix = ?3 WHERE id = ?4",
            params![if is_valid { 1 } else { 0 }, new_size as i64, new_mtime, id],
        )
        .map_err(|e| HgaError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn get_profile_files(&self, game_id: &str, limit: usize) -> Result<Vec<ProfileFileEntry>> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, game_id, file_path, file_size, mtime_unix, access_count, startup_score, etw_offset_bytes, etw_read_bytes, is_valid, last_seen_at
                 FROM profile_files
                 WHERE game_id = ?1
                 ORDER BY is_valid DESC, startup_score DESC, access_count DESC
                 LIMIT ?2",
            )
            .map_err(|e| HgaError::Database(e.to_string()))?;

        let rows = stmt
            .query_map(params![game_id, limit as i64], |row| {
                Ok(ProfileFileEntry {
                    id: row.get(0)?,
                    game_id: row.get(1)?,
                    file_path: row.get(2)?,
                    file_size: row.get::<_, i64>(3)? as u64,
                    mtime_unix: row.get(4)?,
                    access_count: row.get::<_, i64>(5)? as u32,
                    startup_score: row.get(6)?,
                    etw_offset_bytes: row.get::<_, Option<i64>>(7)?.map(|v| v as u64),
                    etw_read_bytes: row.get::<_, Option<i64>>(8)?.map(|v| v as u64),
                    is_valid: row.get::<_, i32>(9)? != 0,
                    last_seen_at: row.get(10)?,
                })
            })
            .map_err(|e| HgaError::Database(e.to_string()))?;

        let mut list = Vec::new();
        for r in rows {
            list.push(r.map_err(|e| HgaError::Database(e.to_string()))?);
        }
        Ok(list)
    }

    pub fn get_profile_summary(&self, game_id: &str) -> Result<GameProfileSummary> {
        let conn = self.lock_conn()?;
        let meta: Option<(String, String)> = conn
            .query_row(
                "SELECT source_tier, updated_at FROM game_profiles WHERE game_id = ?1",
                params![game_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|e| HgaError::Database(e.to_string()))?;

        let (total_files, valid_files, total_bytes): (i64, i64, i64) = conn
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(CASE WHEN is_valid = 1 THEN 1 ELSE 0 END), 0), COALESCE(SUM(CASE WHEN is_valid = 1 THEN file_size ELSE 0 END), 0)
                 FROM profile_files WHERE game_id = ?1",
                params![game_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .map_err(|e| HgaError::Database(e.to_string()))?;

        let (source_tier, updated_at) = match meta {
            Some((tier, ts)) => (ProfileSourceTier::from_str_lossy(&tier), Some(ts)),
            None => (ProfileSourceTier::Heuristic, None),
        };

        Ok(GameProfileSummary {
            game_id: game_id.to_string(),
            source_tier,
            total_files: total_files as usize,
            valid_files: valid_files as usize,
            total_bytes: total_bytes as u64,
            updated_at,
        })
    }

    // --- Benchmarks ---

    pub fn insert_benchmark(&self, run: &BenchmarkRun) -> Result<()> {
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO benchmark_runs
             (id, game_id, game_name, mode, cache_condition, duration_ms, bytes_read, throughput_mbps, peak_disk_util_pct, avg_read_latency_ms, avail_ram_before_mb, avail_ram_after_mb, files_tested, notes, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                run.id,
                run.game_id,
                run.game_name,
                run.mode.as_str(),
                run.cache_condition.as_str(),
                run.duration_ms as i64,
                run.bytes_read as i64,
                run.throughput_mbps,
                run.peak_disk_util_pct,
                run.avg_read_latency_ms,
                run.avail_ram_before_mb as i64,
                run.avail_ram_after_mb as i64,
                run.files_tested as i64,
                run.notes,
                run.created_at
            ],
        )
        .map_err(|e| HgaError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn list_benchmarks(&self, game_id: Option<&str>, limit: usize) -> Result<Vec<BenchmarkRun>> {
        let conn = self.lock_conn()?;
        let mut results = Vec::new();
        let sql = if game_id.is_some() {
            "SELECT id, game_id, game_name, mode, cache_condition, duration_ms, bytes_read, throughput_mbps, peak_disk_util_pct, avg_read_latency_ms, avail_ram_before_mb, avail_ram_after_mb, files_tested, notes, created_at
             FROM benchmark_runs WHERE game_id = ?1 ORDER BY created_at DESC LIMIT ?2"
        } else {
            "SELECT id, game_id, game_name, mode, cache_condition, duration_ms, bytes_read, throughput_mbps, peak_disk_util_pct, avg_read_latency_ms, avail_ram_before_mb, avail_ram_after_mb, files_tested, notes, created_at
             FROM benchmark_runs ORDER BY created_at DESC LIMIT ?1"
        };

        let mut stmt = conn
            .prepare(sql)
            .map_err(|e| HgaError::Database(e.to_string()))?;

        let row_mapper = |row: &rusqlite::Row<'_>| -> rusqlite::Result<BenchmarkRun> {
            let mode_s: String = row.get(3)?;
            let cond_s: String = row.get(4)?;
            Ok(BenchmarkRun {
                id: row.get(0)?,
                game_id: row.get(1)?,
                game_name: row.get(2)?,
                mode: BenchmarkMode::from_str_lossy(&mode_s),
                cache_condition: CacheCondition::from_str_lossy(&cond_s),
                duration_ms: row.get::<_, i64>(5)? as u64,
                bytes_read: row.get::<_, i64>(6)? as u64,
                throughput_mbps: row.get(7)?,
                peak_disk_util_pct: row.get(8)?,
                avg_read_latency_ms: row.get(9)?,
                avail_ram_before_mb: row.get::<_, i64>(10)? as u64,
                avail_ram_after_mb: row.get::<_, i64>(11)? as u64,
                files_tested: row.get::<_, i64>(12)? as usize,
                notes: row.get(13)?,
                created_at: row.get(14)?,
            })
        };

        if let Some(gid) = game_id {
            let rows = stmt
                .query_map(params![gid, limit as i64], row_mapper)
                .map_err(|e| HgaError::Database(e.to_string()))?;
            for r in rows {
                results.push(r.map_err(|e| HgaError::Database(e.to_string()))?);
            }
        } else {
            let rows = stmt
                .query_map(params![limit as i64], row_mapper)
                .map_err(|e| HgaError::Database(e.to_string()))?;
            for r in rows {
                results.push(r.map_err(|e| HgaError::Database(e.to_string()))?);
            }
        }
        Ok(results)
    }

    // --- Activity Logs ---

    pub fn append_log(&self, level: LogLevel, module: &str, message: &str) -> Result<()> {
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO activity_logs (timestamp, level, module, message) VALUES (?1, ?2, ?3, ?4)",
            params![Utc::now().to_rfc3339(), level.as_str(), module, message],
        )
        .map_err(|e| HgaError::Database(e.to_string()))?;

        // Keep log table bounded so DB and UI never bloat over time.
        let _ = conn.execute(
            "DELETE FROM activity_logs WHERE id <= (SELECT MAX(id) - ?1 FROM activity_logs)",
            params![MAX_ACTIVITY_LOGS],
        );
        Ok(())
    }

    pub fn list_logs(&self, limit: usize) -> Result<Vec<ActivityLogEntry>> {
        let capped = limit.clamp(1, 500);
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, timestamp, level, module, message
                 FROM activity_logs ORDER BY id DESC LIMIT ?1",
            )
            .map_err(|e| HgaError::Database(e.to_string()))?;
        let rows = stmt
            .query_map(params![capped as i64], |row| {
                let lvl: String = row.get(2)?;
                Ok(ActivityLogEntry {
                    id: row.get(0)?,
                    timestamp: row.get(1)?,
                    level: LogLevel::from_str_lossy(&lvl),
                    module: row.get(3)?,
                    message: row.get(4)?,
                })
            })
            .map_err(|e| HgaError::Database(e.to_string()))?;

        let mut logs = Vec::new();
        for r in rows {
            logs.push(r.map_err(|e| HgaError::Database(e.to_string()))?);
        }
        Ok(logs)
    }

    pub fn clear_logs(&self) -> Result<()> {
        let conn = self.lock_conn()?;
        conn.execute("DELETE FROM activity_logs", [])
            .map_err(|e| HgaError::Database(e.to_string()))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_and_sanitization() {
        let db = Storage::open_in_memory().unwrap();
        let default = db.get_settings().unwrap();
        assert_eq!(default.max_ram_budget_pct, 40);

        let mut modified = default;
        modified.max_ram_budget_pct = 90; // clamped to 65
        modified.min_free_ram_mb = 2048;
        let saved = db.save_settings(&modified).unwrap();
        assert_eq!(saved.max_ram_budget_pct, 65);

        let loaded = db.get_settings().unwrap();
        assert_eq!(loaded.max_ram_budget_pct, 65);
        assert_eq!(loaded.min_free_ram_mb, 2048);
    }

    #[test]
    fn drive_override_and_logs_persist() {
        let db = Storage::open_in_memory().unwrap();
        db.set_drive_override("D:", Some(MediaKind::Hdd)).unwrap();
        let overrides = db.get_drive_overrides().unwrap();
        assert_eq!(overrides.get("D"), Some(&MediaKind::Hdd));

        db.append_log(LogLevel::Info, "test", "Storage initialized")
            .unwrap();
        let logs = db.list_logs(10).unwrap();
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].message, "Storage initialized");
    }

    #[test]
    fn game_and_profile_cascade_delete() {
        let db = Storage::open_in_memory().unwrap();
        let now = Utc::now().to_rfc3339();
        let game = GameEntry {
            id: "g1".into(),
            name: "Test Game".into(),
            exe_path: r"D:\Games\Test\game.exe".into(),
            install_dir: r"D:\Games\Test".into(),
            drive_letter: "D".into(),
            effective_media: MediaKind::Hdd,
            launch_args: String::new(),
            enabled: true,
            last_played_at: None,
            created_at: now.clone(),
            updated_at: now.clone(),
        };
        db.insert_game(&game).unwrap();
        db.upsert_profile_files(
            "g1",
            ProfileSourceTier::Heuristic,
            &[ProfileFileEntry {
                id: 0,
                game_id: "g1".into(),
                file_path: r"D:\Games\Test\data.pak".into(),
                file_size: 1024 * 1024,
                mtime_unix: 1_700_000_000,
                access_count: 2,
                startup_score: 0.9,
                etw_offset_bytes: None,
                etw_read_bytes: None,
                is_valid: true,
                last_seen_at: now,
            }],
        )
        .unwrap();

        let summary = db.get_profile_summary("g1").unwrap();
        assert_eq!(summary.valid_files, 1);

        db.delete_game("g1").unwrap();
        assert!(db.get_game("g1").unwrap().is_none());
        assert_eq!(db.get_profile_files("g1", 10).unwrap().len(), 0);
    }
}
