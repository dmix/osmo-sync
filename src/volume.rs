//! Locate the camera's source folder.
//!
//! Strategy 1: match `volume_glob` against volume names under `/Volumes`.
//! Strategy 2 (fallback): any mounted volume whose `source_subdir` contains a
//! `DJI_*.MP4` signature file.

use crate::config::Config;
use glob::Pattern;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// Return the source directory to sync from, or `None` if no camera is present.
pub fn find_source(cfg: &Config) -> Option<PathBuf> {
    // Explicit override (testing, or re-importing an already-offloaded folder).
    if let Some(dir) = &cfg.source_dir {
        return if dir.is_dir() {
            Some(dir.clone())
        } else {
            None
        };
    }

    let volumes = match std::fs::read_dir("/Volumes") {
        Ok(v) => v,
        Err(_) => return None,
    };
    let entries: Vec<PathBuf> = volumes
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();

    // Strategy 1: name glob.
    if let Ok(pattern) = Pattern::new(&cfg.volume_glob) {
        for vol in &entries {
            let name = vol.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if pattern.matches(name) {
                let src = vol.join(&cfg.source_subdir);
                if src.is_dir() {
                    return Some(src);
                }
            }
        }
    }

    // Strategy 2: signature detection (any volume with DCIM/DJI_*.MP4).
    for vol in &entries {
        let src = vol.join(&cfg.source_subdir);
        if src.is_dir() && has_dji_signature(&src) {
            return Some(src);
        }
    }

    None
}

/// True if `src` contains at least one `DJI_*.MP4` file within a few levels.
fn has_dji_signature(src: &Path) -> bool {
    for entry in WalkDir::new(src)
        .max_depth(3)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if !entry.file_type().is_file() {
            continue;
        }
        if let Some(name) = entry.file_name().to_str() {
            let upper = name.to_ascii_uppercase();
            if upper.starts_with("DJI_") && upper.ends_with(".MP4") {
                return true;
            }
        }
    }
    false
}
