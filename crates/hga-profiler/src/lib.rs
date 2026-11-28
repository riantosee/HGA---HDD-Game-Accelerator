use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use chrono::Utc;
use hga_core::{
    GameEntry, GameProfileDetail, GameProfileSummary, HgaError, ProfileFileEntry,
    ProfileSourceTier, Result, RevalidationReport,
};
use hga_storage::Storage;
use hga_windows::capture_etw_file_reads;

const MAX_WALK_FILES: usize = 6000;
const MAX_WALK_DEPTH: usize = 6;
const MAX_PROFILED_FILES: usize = 400;
const MIN_ASSET_BYTES: u64 = 4 * 1024;
const GIANT_ARCHIVE_BYTES: u64 = 512 * 1024 * 1024;

const IGNORED_DIRS: &[&str] = &[
    "_commonredist",
    "directx",
    "vcredist",
    "redist",
    "dotnet",
    "support",
    "crashdumps",
    "logs",
    "__installer",
    ".git",
];

const IGNORED_EXTS: &[&str] = &[
    "log", "txt", "md", "pdf", "html", "htm", "dmp", "tmp", "bak", "pdb", "msi", "cab", "url",
    "lnk", "png", "jpg", "jpeg", "bmp", "ico", "mp4", "mkv", "avi",
];

const HIGH_VALUE_EXTS: &[&str] = &[
    "pak", "vpk", "ba2", "bsa", "wad", "arc", "rpf", "assets", "bundle", "pck", "upk", "uasset",
    "ucas", "utoc", "cas", "sb", "toc", "big", "idx", "manifest", "shader", "cso", "pso", "dxil",
    "cache", "bin", "dat", "resource", "resS", "lvl", "map",
];

const STARTUP_KEYWORDS: &[&str] = &[
    "startup", "boot", "common", "core", "global", "shader", "engine", "base", "init", "ui",
    "menu", "main", "preload",
];

pub struct GameProfiler;

impl GameProfiler {
    pub fn new() -> Self {
        Self
    }

    pub fn summary(&self, storage: &Storage, game_id: &str) -> Result<GameProfileSummary> {
        storage.get_profile_summary(game_id)
    }

    pub fn detail(&self, storage: &Storage, game_id: &str, limit: usize) -> Result<GameProfileDetail> {
        let summary = storage.get_profile_summary(game_id)?;
        let files = storage.get_profile_files(game_id, limit.clamp(1, 500))?;
        Ok(GameProfileDetail { summary, files })
    }

    /// Tier-1 Standard-User profiler: performs a bounded walk of the registered game's
    /// install directory, ranks startup-relevant binaries & assets, and persists metadata.
    pub fn scan_tier1(&self, storage: &Storage, game: &GameEntry) -> Result<GameProfileSummary> {
        let install_dir = Path::new(&game.install_dir);
        if !install_dir.exists() || !install_dir.is_dir() {
            return Err(HgaError::NotFound(format!(
                "Game install directory missing: {}",
                game.install_dir
            )));
        }

        let exe_lower = game.exe_path.to_ascii_lowercase();
        let exe_dir_lower = Path::new(&game.exe_path)
            .parent()
            .map(|p| p.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();

        let mut queue: VecDeque<(PathBuf, usize)> = VecDeque::new();
        queue.push_back((install_dir.to_path_buf(), 0));

        let mut visited = 0usize;
        let mut candidates: Vec<ProfileFileEntry> = Vec::new();
        let now = Utc::now().to_rfc3339();

        while let Some((dir, depth)) = queue.pop_front() {
            if visited >= MAX_WALK_FILES {
                break;
            }
            let Ok(read_dir) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry_res in read_dir.flatten() {
                if visited >= MAX_WALK_FILES {
                    break;
                }
                let path = entry_res.path();
                let Ok(ft) = entry_res.file_type() else {
                    continue;
                };
                if ft.is_symlink() {
                    continue;
                }

                if ft.is_dir() {
                    if depth < MAX_WALK_DEPTH {
                        let name_lower = entry_res.file_name().to_string_lossy().to_ascii_lowercase();
                        if !IGNORED_DIRS.iter().any(|d| *d == name_lower) {
                            queue.push_back((path, depth + 1));
                        }
                    }
                    continue;
                }

                if !ft.is_file() {
                    continue;
                }
                visited += 1;

                let Ok(meta) = entry_res.metadata() else {
                    continue;
                };
                let size = meta.len();
                let mtime = file_mtime_unix(&meta);

                let Some(score) = score_file(&path, size, &exe_lower, &exe_dir_lower) else {
                    continue;
                };

                // For giant monolithic archives without ETW offsets, record a conservative
                // initial-header read hint (32 MiB) so preloader never reads 40 GiB blindly.
                let (etw_offset, etw_read) = if size > GIANT_ARCHIVE_BYTES {
                    (Some(0), Some(32 * 1024 * 1024))
                } else {
                    (None, None)
                };

                candidates.push(ProfileFileEntry {
                    id: 0,
                    game_id: game.id.clone(),
                    file_path: path.to_string_lossy().to_string(),
                    file_size: size,
                    mtime_unix: mtime,
                    access_count: 1,
                    startup_score: score,
                    etw_offset_bytes: etw_offset,
                    etw_read_bytes: etw_read,
                    is_valid: true,
                    last_seen_at: now.clone(),
                });
            }
        }

        candidates.sort_by(|a, b| {
            b.startup_score
                .partial_cmp(&a.startup_score)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.file_size.cmp(&b.file_size))
        });
        candidates.truncate(MAX_PROFILED_FILES);

        storage.upsert_profile_files(&game.id, ProfileSourceTier::Heuristic, &candidates)?;
        storage.get_profile_summary(&game.id)
    }

    /// Revalidates every persisted profile entry against live filesystem metadata.
    /// Marks deleted files invalid and refreshes changed sizes/timestamps.
    pub fn revalidate(&self, storage: &Storage, game_id: &str) -> Result<RevalidationReport> {
        let entries = storage.get_profile_files(game_id, 1000)?;
        let mut report = RevalidationReport {
            checked: entries.len(),
            valid: 0,
            updated: 0,
            invalidated: 0,
        };

        for entry in entries {
            let path = Path::new(&entry.file_path);
            match std::fs::metadata(path) {
                Ok(meta) if meta.is_file() => {
                    let size = meta.len();
                    let mtime = file_mtime_unix(&meta);
                    let changed = size != entry.file_size || mtime != entry.mtime_unix || !entry.is_valid;
                    if changed {
                        storage.set_profile_file_validity(entry.id, true, size, mtime)?;
                        report.updated += 1;
                    }
                    report.valid += 1;
                }
                _ => {
                    if entry.is_valid {
                        storage.set_profile_file_validity(
                            entry.id,
                            false,
                            entry.file_size,
                            entry.mtime_unix,
                        )?;
                        report.invalidated += 1;
                    }
                }
            }
        }

        Ok(report)
    }

    /// Tier-2 optional elevated ETW kernel file capture scoped strictly to `game.install_dir`.
    pub fn capture_etw(
        &self,
        storage: &Storage,
        game: &GameEntry,
        target_pid: Option<u32>,
        duration_secs: u64,
    ) -> Result<GameProfileSummary> {
        let install_dir = Path::new(&game.install_dir);
        let observations =
            capture_etw_file_reads(install_dir, target_pid, Duration::from_secs(duration_secs))?;

        let now = Utc::now().to_rfc3339();
        let mut entries = Vec::with_capacity(observations.len());
        let total = observations.len().max(1) as f64;

        for (idx, obs) in observations.into_iter().enumerate() {
            let path = Path::new(&obs.file_path);
            let Ok(meta) = std::fs::metadata(path) else {
                continue;
            };
            if !meta.is_file() {
                continue;
            }
            // Earlier reads during launch receive higher startup priority (0.75..1.00).
            let order_weight = 1.0 - (idx as f64 / total) * 0.25;
            let score = (order_weight * 100.0).round() / 100.0;

            entries.push(ProfileFileEntry {
                id: 0,
                game_id: game.id.clone(),
                file_path: obs.file_path,
                file_size: meta.len(),
                mtime_unix: file_mtime_unix(&meta),
                access_count: obs.read_events.max(1),
                startup_score: score,
                etw_offset_bytes: Some(obs.first_offset),
                etw_read_bytes: Some(obs.total_bytes_read.min(meta.len())),
                is_valid: true,
                last_seen_at: now.clone(),
            });
        }

        if !entries.is_empty() {
            storage.upsert_profile_files(&game.id, ProfileSourceTier::EtwKernel, &entries)?;
        }
        storage.get_profile_summary(&game.id)
    }
}

impl Default for GameProfiler {
    fn default() -> Self {
        Self::new()
    }
}

pub fn file_mtime_unix(meta: &std::fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn score_file(
    path: &Path,
    size: u64,
    exe_lower: &str,
    exe_dir_lower: &str,
) -> Option<f64> {
    if size == 0 {
        return None;
    }

    let path_lower = path.to_string_lossy().to_ascii_lowercase();
    if path_lower == exe_lower {
        return Some(1.0);
    }

    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if file_name.starts_with("unins") || file_name.contains("crashhandler") {
        return None;
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if IGNORED_EXTS.iter().any(|&ignored| ignored == ext) {
        return None;
    }

    let parent_lower = path
        .parent()
        .map(|p| p.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let in_exe_dir = !exe_dir_lower.is_empty() && parent_lower == exe_dir_lower;

    // Core DLLs next to the main executable are always loaded on startup
    if ext == "dll" && in_exe_dir {
        return Some(0.90);
    }

    if size < MIN_ASSET_BYTES {
        return None;
    }

    let mut score: f64 = if ext == "dll" {
        0.72
    } else if HIGH_VALUE_EXTS.iter().any(|&hv| hv.eq_ignore_ascii_case(&ext)) {
        0.76
    } else if ext == "exe" {
        0.45
    } else {
        // Generic data files > 256 KiB still have moderate relevance
        if size >= 256 * 1024 {
            0.48
        } else {
            return None;
        }
    };

    if STARTUP_KEYWORDS.iter().any(|kw| path_lower.contains(kw)) {
        score += 0.14;
    }
    if in_exe_dir {
        score += 0.05;
    }

    // Sweet-spot bonus for 64 KiB – 128 MiB files (high HDD seek savings per MB of Standby RAM)
    if (64 * 1024..=128 * 1024 * 1024).contains(&size) {
        score += 0.06;
    } else if size > GIANT_ARCHIVE_BYTES {
        score -= 0.12;
    }

    Some((score.clamp(0.1, 0.99) * 100.0).round() / 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scores_exe_dll_and_startup_assets_above_clutter() {
        let exe = r"d:\game\cyber\game.exe";
        let dir = r"d:\game\cyber";

        let s_exe = score_file(Path::new(r"D:\GAME\Cyber\game.exe"), 50_000_000, exe, dir).unwrap();
        let s_dll = score_file(Path::new(r"D:\GAME\Cyber\engine.dll"), 4_000_000, exe, dir).unwrap();
        let s_pak = score_file(
            Path::new(r"D:\GAME\Cyber\content\startup_shaders.pak"),
            32_000_000,
            exe,
            dir,
        )
        .unwrap();
        let s_log = score_file(Path::new(r"D:\GAME\Cyber\debug.log"), 500_000, exe, dir);
        let s_unins = score_file(Path::new(r"D:\GAME\Cyber\unins000.exe"), 2_000_000, exe, dir);

        assert_eq!(s_exe, 1.0);
        assert!(s_dll >= 0.85);
        assert!(s_pak >= 0.85);
        assert!(s_log.is_none());
        assert!(s_unins.is_none());
    }
}
