use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::UNIX_EPOCH;

use chrono::Utc;
use hga_core::{
    MemorySnapshot, PreloadCandidate, PreloadPlan, PreloadProgress, PreloadStatus,
    ProfileFileEntry, Result,
};
use hga_windows::read_file_sequential_cached;

/// Default freshness window (10 minutes) to avoid redundant Standby List reads in the same session.
const DEFAULT_FRESHNESS_MS: i64 = 10 * 60 * 1000;
const MAX_LEDGER_ENTRIES: usize = 2000;

#[derive(Debug, Clone)]
pub struct LedgerRecord {
    pub file_size: u64,
    pub mtime_unix: i64,
    pub offset_bytes: u64,
    pub bytes_read: u64,
    pub preloaded_at_ms: i64,
}

/// Tracks files warmed into the Windows Standby List during the current session
/// so redundant reads are skipped honestly without claiming fabricated cache-hit ratios.
#[derive(Debug, Default)]
pub struct SessionCacheLedger {
    records: HashMap<String, LedgerRecord>,
}

impl SessionCacheLedger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_fresh(
        &self,
        path: &str,
        file_size: u64,
        mtime_unix: i64,
        offset_bytes: u64,
        bytes_needed: u64,
        now_ms: i64,
    ) -> bool {
        let Some(rec) = self.records.get(&path.to_ascii_lowercase()) else {
            return false;
        };
        rec.file_size == file_size
            && rec.mtime_unix == mtime_unix
            && rec.offset_bytes <= offset_bytes
            && rec.bytes_read >= bytes_needed
            && now_ms.saturating_sub(rec.preloaded_at_ms) <= DEFAULT_FRESHNESS_MS
    }

    pub fn record(
        &mut self,
        path: &str,
        file_size: u64,
        mtime_unix: i64,
        offset_bytes: u64,
        bytes_read: u64,
        now_ms: i64,
    ) {
        if self.records.len() >= MAX_LEDGER_ENTRIES {
            // Evict oldest half to keep memory strictly bounded.
            let cutoff = now_ms - DEFAULT_FRESHNESS_MS;
            self.records.retain(|_, v| v.preloaded_at_ms >= cutoff);
            if self.records.len() >= MAX_LEDGER_ENTRIES {
                self.records.clear();
            }
        }
        self.records.insert(
            path.to_ascii_lowercase(),
            LedgerRecord {
                file_size,
                mtime_unix,
                offset_bytes,
                bytes_read,
                preloaded_at_ms: now_ms,
            },
        );
    }

    pub fn clear(&mut self) {
        self.records.clear();
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }
}

pub fn idle_progress() -> PreloadProgress {
    PreloadProgress {
        job_id: None,
        game_id: None,
        game_name: None,
        status: PreloadStatus::Idle,
        files_total: 0,
        files_completed: 0,
        files_skipped_fresh: 0,
        bytes_budget: 0,
        bytes_planned: 0,
        bytes_read: 0,
        current_file: None,
        throughput_mbps: 0.0,
        started_at_ms: None,
        updated_at_ms: Utc::now().timestamp_millis(),
        reason: None,
    }
}

fn live_metadata(path: &Path) -> Option<(u64, i64)> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    Some((meta.len(), mtime))
}

/// Builds a conservative, metadata-validated preload plan bounded by live available RAM budget.
pub fn build_preload_plan(
    game_id: &str,
    game_name: &str,
    profile_files: &[ProfileFileEntry],
    memory: &MemorySnapshot,
    ledger: &SessionCacheLedger,
) -> PreloadPlan {
    let budget = memory.recommended_preload_budget_bytes;
    let now_ms = Utc::now().timestamp_millis();
    let mut candidates = Vec::new();
    let mut planned_bytes = 0u64;
    let mut skipped_fresh_files = 0usize;

    if budget == 0 {
        return PreloadPlan {
            game_id: game_id.to_string(),
            game_name: game_name.to_string(),
            budget_bytes: 0,
            planned_bytes: 0,
            skipped_fresh_files: 0,
            memory_pressure: memory.pressure,
            candidates,
        };
    }

    // Sort copy by startup_score DESC, access_count DESC
    let mut ranked: Vec<&ProfileFileEntry> = profile_files.iter().filter(|f| f.is_valid).collect();
    ranked.sort_by(|a, b| {
        b.startup_score
            .partial_cmp(&a.startup_score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.access_count.cmp(&a.access_count))
    });

    for entry in ranked {
        if planned_bytes >= budget {
            break;
        }
        let path = Path::new(&entry.file_path);
        let Some((live_size, live_mtime)) = live_metadata(path) else {
            continue;
        };
        if live_size == 0 {
            continue;
        }

        let offset = entry.etw_offset_bytes.unwrap_or(0).min(live_size);
        let available_from_offset = live_size.saturating_sub(offset);
        if available_from_offset == 0 {
            continue;
        }

        let desired = entry
            .etw_read_bytes
            .unwrap_or(available_from_offset)
            .min(available_from_offset);
        let remaining_budget = budget.saturating_sub(planned_bytes);
        let bytes_to_read = desired.min(remaining_budget);
        if bytes_to_read == 0 {
            break;
        }

        if ledger.is_fresh(
            &entry.file_path,
            live_size,
            live_mtime,
            offset,
            bytes_to_read,
            now_ms,
        ) {
            skipped_fresh_files += 1;
            continue;
        }

        planned_bytes = planned_bytes.saturating_add(bytes_to_read);
        candidates.push(PreloadCandidate {
            file_path: entry.file_path.clone(),
            file_size: live_size,
            mtime_unix: live_mtime,
            score: entry.startup_score,
            offset_bytes: offset,
            bytes_to_read,
        });
    }

    PreloadPlan {
        game_id: game_id.to_string(),
        game_name: game_name.to_string(),
        budget_bytes: budget,
        planned_bytes,
        skipped_fresh_files,
        memory_pressure: memory.pressure,
        candidates,
    }
}

/// Streams a single candidate file into Windows Standby List using sequential buffered read.
pub fn warm_candidate<F>(
    candidate: &PreloadCandidate,
    chunk_size_bytes: usize,
    cancel: &AtomicBool,
    on_chunk: F,
) -> Result<u64>
where
    F: FnMut(u64) -> Result<()>,
{
    read_file_sequential_cached(
        Path::new(&candidate.file_path),
        candidate.offset_bytes,
        Some(candidate.bytes_to_read),
        chunk_size_bytes,
        cancel,
        on_chunk,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use hga_core::MemoryPressure;

    #[test]
    fn plan_enforces_ram_budget_and_skips_fresh_ledger_entries() {
        let dir = std::env::temp_dir().join(format!("hga_preloader_ut_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let f1 = dir.join("a_high.bin");
        let f2 = dir.join("b_mid.bin");
        std::fs::write(&f1, vec![1u8; 600 * 1024]).unwrap();
        std::fs::write(&f2, vec![2u8; 600 * 1024]).unwrap();
        let (s1, m1) = live_metadata(&f1).unwrap();
        let (s2, m2) = live_metadata(&f2).unwrap();

        let files = vec![
            ProfileFileEntry {
                id: 1,
                game_id: "g".into(),
                file_path: f1.to_string_lossy().to_string(),
                file_size: s1,
                mtime_unix: m1,
                access_count: 1,
                startup_score: 0.95,
                etw_offset_bytes: None,
                etw_read_bytes: None,
                is_valid: true,
                last_seen_at: String::new(),
            },
            ProfileFileEntry {
                id: 2,
                game_id: "g".into(),
                file_path: f2.to_string_lossy().to_string(),
                file_size: s2,
                mtime_unix: m2,
                access_count: 1,
                startup_score: 0.70,
                etw_offset_bytes: None,
                etw_read_bytes: None,
                is_valid: true,
                last_seen_at: String::new(),
            },
        ];

        let mem = MemorySnapshot {
            total_phys_bytes: 12 * 1024 * 1024 * 1024,
            avail_phys_bytes: 4 * 1024 * 1024 * 1024,
            used_phys_bytes: 8 * 1024 * 1024 * 1024,
            memory_load_pct: 65,
            pressure: MemoryPressure::Normal,
            recommended_preload_budget_bytes: 900 * 1024, // fits f1 (600K) + partial f2 (300K)
            timestamp_unix_ms: Utc::now().timestamp_millis(),
        };

        let mut ledger = SessionCacheLedger::new();
        let plan1 = build_preload_plan("g", "Game", &files, &mem, &ledger);
        assert_eq!(plan1.planned_bytes, 900 * 1024);
        assert_eq!(plan1.candidates.len(), 2);
        assert_eq!(plan1.candidates[0].bytes_to_read, 600 * 1024);
        assert_eq!(plan1.candidates[1].bytes_to_read, 300 * 1024);

        // Record f1 as already warmed; next plan should skip f1 and only read f2!
        ledger.record(
            &plan1.candidates[0].file_path,
            s1,
            m1,
            0,
            s1,
            Utc::now().timestamp_millis(),
        );
        let plan2 = build_preload_plan("g", "Game", &files, &mem, &ledger);
        assert_eq!(plan2.skipped_fresh_files, 1);
        assert_eq!(plan2.candidates.len(), 1);
        assert_eq!(plan2.candidates[0].file_path, plan1.candidates[1].file_path);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
