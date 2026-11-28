use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use chrono::Utc;
use hga_core::{
    DriveInfo, GameEntry, HgaError, MediaKind, RegisterGameRequest, Result, RunningGameState,
};
use hga_windows::{
    drive_letter_for_path, is_process_alive, list_running_processes, query_process_image_path,
    query_process_telemetry,
};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

pub fn generate_id(prefix: &str) -> String {
    let seq = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}_{:x}_{:x}", Utc::now().timestamp_micros(), seq)
}

#[derive(Debug, Clone)]
struct TrackedProcess {
    game_id: String,
    game_name: String,
    pid: u32,
    exe_name: String,
    started_at_ms: i64,
}

pub struct GameManager {
    tracked: Mutex<HashMap<String, TrackedProcess>>,
}

impl GameManager {
    pub fn new() -> Self {
        Self {
            tracked: Mutex::new(HashMap::new()),
        }
    }

    /// Validates a user-selected game executable & install directory, resolving physical media type.
    pub fn build_game_entry(
        &self,
        req: RegisterGameRequest,
        drives: &[DriveInfo],
    ) -> Result<GameEntry> {
        let name = req.name.trim().to_string();
        if name.is_empty() {
            return Err(HgaError::Validation("Game name cannot be empty".into()));
        }

        let raw_exe = PathBuf::from(req.exe_path.trim());
        if !raw_exe.exists() || !raw_exe.is_file() {
            return Err(HgaError::Validation(format!(
                "Executable does not exist: {}",
                raw_exe.display()
            )));
        }

        let ext = raw_exe
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext != "exe" {
            return Err(HgaError::Validation(
                "Selected file must be a Windows .exe executable".into(),
            ));
        }

        let canon_exe = normalize_windows_path(&raw_exe);
        let install_dir_path = match req.install_dir.as_deref().map(str::trim) {
            Some(dir) if !dir.is_empty() => {
                let p = PathBuf::from(dir);
                if !p.exists() || !p.is_dir() {
                    return Err(HgaError::Validation(format!(
                        "Install directory does not exist: {}",
                        p.display()
                    )));
                }
                normalize_windows_path(&p)
            }
            _ => canon_exe
                .parent()
                .map(Path::to_path_buf)
                .ok_or_else(|| HgaError::Validation("Cannot determine install directory".into()))?,
        };

        let drive_letter = drive_letter_for_path(&canon_exe).ok_or_else(|| {
            HgaError::Validation(format!(
                "Executable must be on a local Windows drive: {}",
                canon_exe.display()
            ))
        })?;

        let effective_media = drives
            .iter()
            .find(|d| d.drive_letter.eq_ignore_ascii_case(&drive_letter))
            .map(|d| d.effective_media)
            .unwrap_or(MediaKind::Unknown);

        let now = Utc::now().to_rfc3339();
        Ok(GameEntry {
            id: generate_id("game"),
            name,
            exe_path: canon_exe.to_string_lossy().to_string(),
            install_dir: install_dir_path.to_string_lossy().to_string(),
            drive_letter,
            effective_media,
            launch_args: req.launch_args.unwrap_or_default().trim().to_string(),
            enabled: true,
            last_played_at: None,
            created_at: now.clone(),
            updated_at: now,
        })
    }

    /// Launches a registered game executable in its install directory and tracks its PID.
    pub fn launch(&self, game: &GameEntry) -> Result<RunningGameState> {
        let exe_path = Path::new(&game.exe_path);
        if !exe_path.exists() {
            return Err(HgaError::NotFound(format!(
                "Game executable missing: {}",
                game.exe_path
            )));
        }

        let args = split_launch_args(&game.launch_args);
        let mut cmd = Command::new(exe_path);
        cmd.current_dir(&game.install_dir);
        if !args.is_empty() {
            cmd.args(&args);
        }

        let child = cmd.spawn().map_err(|e| {
            HgaError::Internal(format!("Failed to launch {}: {e}", game.name))
        })?;
        let pid = child.id();
        let exe_name = exe_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&game.name)
            .to_string();
        let started_at_ms = Utc::now().timestamp_millis();

        if let Ok(mut map) = self.tracked.lock() {
            map.insert(
                game.id.clone(),
                TrackedProcess {
                    game_id: game.id.clone(),
                    game_name: game.name.clone(),
                    pid,
                    exe_name: exe_name.clone(),
                    started_at_ms,
                },
            );
        }

        let telemetry = query_process_telemetry(pid).unwrap_or_default();
        Ok(RunningGameState {
            game_id: game.id.clone(),
            game_name: game.name.clone(),
            pid,
            exe_name,
            started_at_ms,
            read_bytes: telemetry.read_bytes,
            read_ops: telemetry.read_ops,
            write_bytes: telemetry.write_bytes,
            working_set_bytes: telemetry.working_set_bytes,
        })
    }

    /// Detects all currently running registered games (launched via HGA or externally).
    pub fn detect_running_games(&self, games: &[GameEntry]) -> Vec<RunningGameState> {
        let mut states = Vec::new();
        let mut matched_game_ids = HashMap::<String, u32>::new();

        // 1. Check explicitly tracked PIDs first (fast path)
        if let Ok(mut map) = self.tracked.lock() {
            map.retain(|_, t| is_process_alive(t.pid));
            for (gid, t) in map.iter() {
                matched_game_ids.insert(gid.clone(), t.pid);
                let tel = query_process_telemetry(t.pid).unwrap_or_default();
                states.push(RunningGameState {
                    game_id: t.game_id.clone(),
                    game_name: t.game_name.clone(),
                    pid: t.pid,
                    exe_name: t.exe_name.clone(),
                    started_at_ms: t.started_at_ms,
                    read_bytes: tel.read_bytes,
                    read_ops: tel.read_ops,
                    write_bytes: tel.write_bytes,
                    working_set_bytes: tel.working_set_bytes,
                });
            }
        }

        if games.is_empty() {
            return states;
        }

        // 2. Match any externally launched registered game by basename first, then verify full path
        let Ok(procs) = list_running_processes() else {
            return states;
        };

        for game in games {
            if matched_game_ids.contains_key(&game.id) {
                continue;
            }
            let target_name = Path::new(&game.exe_path)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("");
            if target_name.is_empty() {
                continue;
            }

            for proc in &procs {
                if !proc.exe_name.eq_ignore_ascii_case(target_name) {
                    continue;
                }
                let path_matches = query_process_image_path(proc.pid)
                    .map(|p| strip_verbatim_prefix(&p).eq_ignore_ascii_case(&game.exe_path))
                    .unwrap_or(false);
                if path_matches {
                    let started_at_ms = Utc::now().timestamp_millis();
                    let tel = query_process_telemetry(proc.pid).unwrap_or_default();
                    if let Ok(mut map) = self.tracked.lock() {
                        map.insert(
                            game.id.clone(),
                            TrackedProcess {
                                game_id: game.id.clone(),
                                game_name: game.name.clone(),
                                pid: proc.pid,
                                exe_name: proc.exe_name.clone(),
                                started_at_ms,
                            },
                        );
                    }
                    states.push(RunningGameState {
                        game_id: game.id.clone(),
                        game_name: game.name.clone(),
                        pid: proc.pid,
                        exe_name: proc.exe_name.clone(),
                        started_at_ms,
                        read_bytes: tel.read_bytes,
                        read_ops: tel.read_ops,
                        write_bytes: tel.write_bytes,
                        working_set_bytes: tel.working_set_bytes,
                    });
                    break;
                }
            }
        }

        states
    }
}

impl Default for GameManager {
    fn default() -> Self {
        Self::new()
    }
}

fn strip_verbatim_prefix(p: &str) -> &str {
    p.strip_prefix(r"\\?\").unwrap_or(p)
}

fn normalize_windows_path(path: &Path) -> PathBuf {
    let resolved = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let s = resolved.to_string_lossy();
    PathBuf::from(strip_verbatim_prefix(&s))
}

/// Splits a Windows-style command-line argument string respecting double quotes.
pub fn split_launch_args(input: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;

    for ch in input.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            c if c.is_whitespace() && !in_quotes => {
                if !current.is_empty() {
                    args.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        args.push(current);
    }
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_quoted_launch_args() {
        let parsed = split_launch_args(r#"-dx12 -windowed -config "C:\My Games\cfg.ini""#);
        assert_eq!(
            parsed,
            vec!["-dx12", "-windowed", "-config", r"C:\My Games\cfg.ini"]
        );
    }
}
