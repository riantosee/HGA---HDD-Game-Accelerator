use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};

use hga_core::{DetectedGame, DriveInfo, GameEntry, GameSource, HgaError, MediaKind, Result};
use hga_windows::{drive_letter_for_path, read_steam_install_path};

/// Steam app IDs that are shared runtimes/tools rather than actual playable games.
const IGNORED_STEAM_APP_IDS: &[&str] = &[
    "228980", // Steamworks Common Redistributables
    "1070560", "1391110", "1628350", // Steam Linux Runtimes
    "1493710", "1887720", "2180100", "2348590", "2805730", // Proton versions
];

const IGNORED_STEAM_NAME_TOKENS: &[&str] = &[
    "steamworks common redistributables",
    "proton ",
    "steam linux runtime",
    "dedicated server",
    "soundtrack",
    "wallpaper engine",
];

const IGNORED_EXE_SUBSTRINGS: &[&str] = &[
    "unins",
    "crash",
    "unitycrashhandler",
    "installermessage",
    "installer",
    "x360ce",
    "xoutput",
    "xbox360",
    "prereq",
    "redist",
    "vcredist",
    "dxsetup",
    "dotnet",
    "setup",
    "easyanticheat",
    "eac_",
    "battleye",
    "beclient",
    "beservice",
    "updater",
    "patcher",
    "reporter",
    "bugsplat",
    "cefprocess",
    "webhelper",
    "subprocess",
    "activation",
    "touchup",
    "cleanup",
    "directx",
    "physx",
    "openal",
];

const IGNORED_SCAN_DIRS: &[&str] = &[
    "_commonredist",
    "redist",
    "directx",
    "support",
    "tools",
    "easyanticheat",
    "battleye",
    "__installer",
    "crashreport",
    "crashdumps",
    "logs",
    "node_modules",
    ".git",
    "windows",
    "programdata",
    "hga-build",
    "hga-toolchain",
    "$recycle.bin",
    "system volume information",
];

/// Automatically discovers installed games from Steam libraries and Epic Games manifests
/// across all local fixed drives without modifying anything or auto-registering silently.
pub fn discover_installed_games(
    drives: &[DriveInfo],
    existing_games: &[GameEntry],
) -> Vec<DetectedGame> {
    let registered_exes = registered_exe_set(existing_games);
    let mut seen_exes = HashSet::<String>::new();
    let mut found = Vec::new();

    // 1. Steam library roots (Registry + libraryfolders.vdf + drive root fallbacks)
    let steam_libraries = collect_steam_library_paths(drives);
    for lib_root in steam_libraries {
        scan_steam_library(&lib_root, drives, &registered_exes, &mut seen_exes, &mut found);
    }

    // 2. Epic Games Launcher manifests (if present)
    scan_epic_manifests(drives, &registered_exes, &mut seen_exes, &mut found);

    sort_detected(&mut found);
    found
}

/// Scans a user-chosen directory for games (supports a SteamLibrary root, a parent games
/// directory like `D:\Games`, or a single game directory like `D:\Delta Force`).
pub fn scan_custom_folder(
    folder: &Path,
    drives: &[DriveInfo],
    existing_games: &[GameEntry],
) -> Result<Vec<DetectedGame>> {
    if !folder.exists() || !folder.is_dir() {
        return Err(HgaError::Validation(format!(
            "Selected folder does not exist: {}",
            folder.display()
        )));
    }

    let registered_exes = registered_exe_set(existing_games);
    let mut seen_exes = HashSet::<String>::new();
    let mut found = Vec::new();

    // Case 1: User picked a Steam or SteamLibrary folder
    if folder.join("steamapps").is_dir() {
        scan_steam_library(folder, drives, &registered_exes, &mut seen_exes, &mut found);
    } else if folder
        .file_name()
        .and_then(|n| n.to_str())
        .map(|n| n.eq_ignore_ascii_case("steamapps"))
        .unwrap_or(false)
    {
        if let Some(parent) = folder.parent() {
            scan_steam_library(parent, drives, &registered_exes, &mut seen_exes, &mut found);
        }
    }

    // Case 2: Inspect direct subdirectories as candidate game folders (1 level deep)
    let mut subdirs_checked = 0usize;
    if let Ok(entries) = std::fs::read_dir(folder) {
        for entry in entries.flatten() {
            if subdirs_checked >= 200 {
                break;
            }
            let Ok(ft) = entry.file_type() else { continue };
            if !ft.is_dir() || ft.is_symlink() {
                continue;
            }
            let sub_name = entry.file_name().to_string_lossy().to_string();
            let sub_lower = sub_name.to_ascii_lowercase();
            if IGNORED_SCAN_DIRS.iter().any(|d| *d == sub_lower) {
                continue;
            }
            let sub_path = entry.path();
            if sub_path.join("steamapps").is_dir() {
                scan_steam_library(&sub_path, drives, &registered_exes, &mut seen_exes, &mut found);
                continue;
            }
            subdirs_checked += 1;
            if let Some(exe) = pick_best_game_exe(&sub_path, &sub_name, &sub_name) {
                push_detected(
                    sub_name,
                    exe,
                    sub_path,
                    GameSource::Folder,
                    None,
                    drives,
                    &registered_exes,
                    &mut seen_exes,
                    &mut found,
                );
            }
        }
    }

    // Case 3: User directly picked a single game folder itself (e.g. `D:\Delta Force`)
    if found.is_empty() {
        let folder_name = folder
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Detected Game")
            .to_string();
        if let Some(exe) = pick_best_game_exe(folder, &folder_name, &folder_name) {
            push_detected(
                folder_name,
                exe,
                folder.to_path_buf(),
                GameSource::Folder,
                None,
                drives,
                &registered_exes,
                &mut seen_exes,
                &mut found,
            );
        }
    }

    sort_detected(&mut found);
    Ok(found)
}

fn registered_exe_set(existing: &[GameEntry]) -> HashSet<String> {
    existing
        .iter()
        .map(|g| normalize_key(&g.exe_path))
        .collect()
}

fn normalize_key(path: &str) -> String {
    path.trim()
        .strip_prefix(r"\\?\")
        .unwrap_or(path.trim())
        .replace('/', "\\")
        .to_ascii_lowercase()
}

fn normalize_path(path: &Path) -> PathBuf {
    let resolved = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let s = resolved.to_string_lossy();
    PathBuf::from(s.strip_prefix(r"\\?\").unwrap_or(&s))
}

fn collect_steam_library_paths(drives: &[DriveInfo]) -> Vec<PathBuf> {
    let mut roots = Vec::<PathBuf>::new();
    let mut seen = HashSet::<String>::new();

    let mut add_root = |p: PathBuf| {
        if p.join("steamapps").is_dir() {
            let norm = normalize_path(&p);
            let key = normalize_key(&norm.to_string_lossy());
            if seen.insert(key) {
                roots.push(norm);
            }
        }
    };

    let mut primary_steam: Option<PathBuf> = read_steam_install_path().map(PathBuf::from);
    if primary_steam.is_none() {
        let fallback = PathBuf::from(r"C:\Program Files (x86)\Steam");
        if fallback.is_dir() {
            primary_steam = Some(fallback);
        }
    }

    if let Some(steam_dir) = primary_steam {
        let vdf_path = steam_dir.join("steamapps").join("libraryfolders.vdf");
        if let Ok(content) = std::fs::read_to_string(&vdf_path) {
            for lib in parse_steam_library_folders(&content) {
                add_root(PathBuf::from(lib));
            }
        }
        add_root(steam_dir);
    }

    // Also probe conventional SteamLibrary locations on every fixed drive (e.g. D:\SteamLibrary)
    for drive in drives {
        for rel in ["SteamLibrary", "Steam", r"Games\SteamLibrary", r"GAME\SteamLibrary"] {
            let candidate = PathBuf::from(format!(r"{}:\{}", drive.drive_letter, rel));
            add_root(candidate);
        }
    }

    roots
}

fn scan_steam_library(
    lib_root: &Path,
    drives: &[DriveInfo],
    registered_exes: &HashSet<String>,
    seen_exes: &mut HashSet<String>,
    out: &mut Vec<DetectedGame>,
) {
    let steamapps = lib_root.join("steamapps");
    let common_dir = steamapps.join("common");
    let Ok(entries) = std::fs::read_dir(&steamapps) else {
        return;
    };

    for entry in entries.flatten() {
        let fname = entry.file_name().to_string_lossy().to_string();
        if !fname.starts_with("appmanifest_") || !fname.ends_with(".acf") {
            continue;
        }
        let Ok(content) = std::fs::read_to_string(entry.path()) else {
            continue;
        };
        let Some(manifest) = parse_steam_acf(&content) else {
            continue;
        };

        if IGNORED_STEAM_APP_IDS.contains(&manifest.app_id.as_str()) {
            continue;
        }
        let name_lower = manifest.name.to_ascii_lowercase();
        if IGNORED_STEAM_NAME_TOKENS
            .iter()
            .any(|tok| name_lower.contains(tok))
        {
            continue;
        }

        let install_dir = common_dir.join(&manifest.install_dir);
        if !install_dir.is_dir() {
            continue;
        }

        if let Some(exe) = pick_best_game_exe(&install_dir, &manifest.name, &manifest.install_dir) {
            push_detected(
                manifest.name,
                exe,
                install_dir,
                GameSource::Steam,
                Some(manifest.app_id),
                drives,
                registered_exes,
                seen_exes,
                out,
            );
        }
    }
}

fn scan_epic_manifests(
    drives: &[DriveInfo],
    registered_exes: &HashSet<String>,
    seen_exes: &mut HashSet<String>,
    out: &mut Vec<DetectedGame>,
) {
    let manifests_dir = Path::new(r"C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests");
    let Ok(entries) = std::fs::read_dir(manifests_dir) else {
        return;
    };

    for entry in entries.flatten() {
        if entry
            .path()
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| !e.eq_ignore_ascii_case("item"))
            .unwrap_or(true)
        {
            continue;
        }
        let Ok(content) = std::fs::read_to_string(entry.path()) else {
            continue;
        };
        let name = extract_json_string_field(&content, "DisplayName");
        let install_loc = extract_json_string_field(&content, "InstallLocation");
        let launch_exe = extract_json_string_field(&content, "LaunchExecutable");

        let (Some(name), Some(install_loc)) = (name, install_loc) else {
            continue;
        };
        let install_dir = PathBuf::from(install_loc.replace("\\\\", "\\"));
        if !install_dir.is_dir() {
            continue;
        }

        let exe = launch_exe
            .map(|rel| install_dir.join(rel.replace('/', "\\")))
            .filter(|p| p.is_file())
            .or_else(|| pick_best_game_exe(&install_dir, &name, &name));

        if let Some(exe_path) = exe {
            push_detected(
                name,
                exe_path,
                install_dir,
                GameSource::Epic,
                None,
                drives,
                registered_exes,
                seen_exes,
                out,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn push_detected(
    name: String,
    exe_path: PathBuf,
    install_dir: PathBuf,
    source: GameSource,
    steam_app_id: Option<String>,
    drives: &[DriveInfo],
    registered_exes: &HashSet<String>,
    seen_exes: &mut HashSet<String>,
    out: &mut Vec<DetectedGame>,
) {
    let norm_exe = normalize_path(&exe_path);
    let norm_dir = normalize_path(&install_dir);
    let exe_str = norm_exe.to_string_lossy().to_string();
    let key = normalize_key(&exe_str);
    if !seen_exes.insert(key.clone()) {
        return;
    }

    let Some(drive_letter) = drive_letter_for_path(&norm_exe) else {
        return;
    };
    let effective_media = drives
        .iter()
        .find(|d| d.drive_letter.eq_ignore_ascii_case(&drive_letter))
        .map(|d| d.effective_media)
        .unwrap_or(MediaKind::Unknown);

    out.push(DetectedGame {
        name,
        exe_path: exe_str,
        install_dir: norm_dir.to_string_lossy().to_string(),
        drive_letter,
        effective_media,
        source,
        steam_app_id,
        already_registered: registered_exes.contains(&key),
    });
}

fn sort_detected(list: &mut [DetectedGame]) {
    list.sort_by(|a, b| {
        let media_rank = |m: MediaKind| match m {
            MediaKind::Hdd => 0,
            MediaKind::Unknown => 1,
            MediaKind::Ssd => 2,
        };
        media_rank(a.effective_media)
            .cmp(&media_rank(b.effective_media))
            .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
    });
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SteamManifest {
    pub app_id: String,
    pub name: String,
    pub install_dir: String,
}

/// Parses Steam `libraryfolders.vdf` to extract all configured library root paths.
pub fn parse_steam_library_folders(content: &str) -> Vec<String> {
    let mut paths = Vec::new();
    for line in content.lines() {
        if let Some((k, v)) = parse_quoted_pair(line) {
            if k.eq_ignore_ascii_case("path") && !v.is_empty() {
                paths.push(unescape_vdf(&v));
            }
        }
    }
    paths
}

/// Parses a Steam `appmanifest_<id>.acf` file for `appid`, `name`, and `installdir`.
pub fn parse_steam_acf(content: &str) -> Option<SteamManifest> {
    let mut app_id = None;
    let mut name = None;
    let mut install_dir = None;

    for line in content.lines() {
        let Some((k, v)) = parse_quoted_pair(line) else {
            continue;
        };
        match k.to_ascii_lowercase().as_str() {
            "appid" if app_id.is_none() => app_id = Some(v),
            "name" if name.is_none() => name = Some(unescape_vdf(&v)),
            "installdir" if install_dir.is_none() => install_dir = Some(unescape_vdf(&v)),
            _ => {}
        }
    }

    Some(SteamManifest {
        app_id: app_id?,
        name: name?,
        install_dir: install_dir?,
    })
}

fn parse_quoted_pair(line: &str) -> Option<(String, String)> {
    let mut iter = line.split('"');
    let _before = iter.next()?;
    let key = iter.next()?.to_string();
    let _mid = iter.next()?;
    let val = iter.next()?.to_string();
    Some((key, val))
}

fn unescape_vdf(s: &str) -> String {
    s.replace("\\\\", "\\").replace('/', "\\")
}

fn extract_json_string_field(content: &str, field: &str) -> Option<String> {
    let needle = format!("\"{field}\"");
    for line in content.lines() {
        let Some(pos) = line.find(&needle) else {
            continue;
        };
        let rest = &line[pos + needle.len()..];
        let colon = rest.find(':')?;
        let after = rest[colon + 1..].trim();
        if let Some(stripped) = after.strip_prefix('"') {
            let end = stripped.find('"')?;
            return Some(stripped[..end].to_string());
        }
    }
    None
}

fn alnum_lower(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// Selects the most likely main game executable inside `game_dir`, handling Unity,
/// Unreal Engine (`Binaries\Win64`), RE Engine, and filtering out crash/controller/redist tools.
pub fn pick_best_game_exe(game_dir: &Path, game_name: &str, install_dir_name: &str) -> Option<PathBuf> {
    let name_norm = alnum_lower(game_name);
    let dir_norm = alnum_lower(install_dir_name);

    let mut queue = VecDeque::<(PathBuf, usize)>::new();
    queue.push_back((game_dir.to_path_buf(), 0));

    let mut best: Option<(f64, PathBuf)> = None;
    let mut visited_dirs = 0usize;

    while let Some((dir, depth)) = queue.pop_front() {
        if visited_dirs >= 120 {
            break;
        }
        visited_dirs += 1;

        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(ft) = entry.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            let path = entry.path();

            if ft.is_dir() {
                if depth < 3 {
                    let dn = entry.file_name().to_string_lossy().to_ascii_lowercase();
                    if !IGNORED_SCAN_DIRS.iter().any(|bad| dn.contains(bad)) {
                        queue.push_back((path, depth + 1));
                    }
                }
                continue;
            }

            if !ft.is_file() {
                continue;
            }
            let is_exe = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("exe"))
                .unwrap_or(false);
            if !is_exe {
                continue;
            }

            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if IGNORED_EXE_SUBSTRINGS.iter().any(|bad| stem.contains(bad)) {
                continue;
            }

            let Ok(meta) = entry.metadata() else { continue };
            let size_bytes = meta.len();
            if size_bytes < 64 * 1024 {
                continue;
            }

            let path_lower = path.to_string_lossy().to_ascii_lowercase();
            let stem_norm = alnum_lower(&stem);

            let mut score = 0.0f64;

            // Size contribution (log scale favors genuine game binaries over small tools)
            let size_mb = size_bytes as f64 / (1024.0 * 1024.0);
            score += (size_mb + 1.0).log2() * 22.0;

            // Location signals
            if depth == 0 {
                score += 32.0;
            } else if path_lower.contains(r"\binaries\win64\") {
                score += 55.0;
            } else if path_lower.contains(r"\bin\") || path_lower.contains(r"\x64\") {
                score += 20.0;
            } else {
                score -= (depth as f64) * 6.0;
            }

            // Name affinity signals (crucial for small Unity bootstrappers like Subnautica.exe)
            if !stem_norm.is_empty() {
                if stem_norm == name_norm || stem_norm == dir_norm {
                    score += 120.0;
                } else if stem_norm.len() >= 3
                    && (name_norm.contains(&stem_norm)
                        || dir_norm.contains(&stem_norm)
                        || stem_norm.contains(&name_norm))
                {
                    score += 45.0;
                }
            }

            // Penalize 32-bit fallbacks or generic secondary launchers
            if stem.ends_with("32") || stem.contains("win32") || stem.contains("x86") {
                score -= 40.0;
            }
            if stem == "launcher" || stem.contains("config") || stem.contains("benchmark") {
                score -= 35.0;
            }
            if stem.contains("shipping") || stem.contains("x64") || stem.contains("win64") {
                score += 18.0;
            }

            let replace = match &best {
                None => true,
                Some((best_score, _)) => score > *best_score,
            };
            if replace {
                best = Some((score, path));
            }
        }
    }

    best.map(|(_, p)| p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_steam_libraryfolders_vdf_and_acf() {
        let vdf = r#"
"libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
	}
	"1"
	{
		"path"		"D:\\SteamLibrary"
	}
}
"#;
        let libs = parse_steam_library_folders(vdf);
        assert_eq!(libs, vec![r"C:\Program Files (x86)\Steam", r"D:\SteamLibrary"]);

        let acf = r#"
"AppState"
{
	"appid"		"952060"
	"name"		"Resident Evil 3"
	"installdir"		"RE3"
}
"#;
        let m = parse_steam_acf(acf).unwrap();
        assert_eq!(m.app_id, "952060");
        assert_eq!(m.name, "Resident Evil 3");
        assert_eq!(m.install_dir, "RE3");
    }

    #[test]
    fn picks_main_exe_over_crash_and_controller_utilities() {
        let dir = std::env::temp_dir().join(format!("hga_disc_ut_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        std::fs::write(dir.join("re3.exe"), vec![0u8; 4 * 1024 * 1024]).unwrap();
        std::fs::write(dir.join("CrashReport_FMMBACKUP.exe"), vec![0u8; 6 * 1024 * 1024]).unwrap();
        std::fs::write(dir.join("x360ce_x64.exe"), vec![0u8; 2 * 1024 * 1024]).unwrap();

        let picked = pick_best_game_exe(&dir, "Resident Evil 3", "RE3").unwrap();
        assert!(picked.ends_with("re3.exe"), "got {:?}", picked);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
