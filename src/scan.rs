//! Scan the source folder for files matching the configured extensions.

use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// Recursively collect files under `src` whose extension (case-insensitive)
/// is in `extensions` (already normalized: lower-case, no dot).
pub fn collect_files(src: &Path, extensions: &[String]) -> Vec<PathBuf> {
    WalkDir::new(src)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .map(|e| e.into_path())
        .filter(|p| matches_ext(p, extensions))
        .collect()
}

fn matches_ext(path: &Path, extensions: &[String]) -> bool {
    match path.extension().and_then(|e| e.to_str()) {
        Some(ext) => {
            let ext = ext.to_ascii_lowercase();
            extensions.iter().any(|e| *e == ext)
        }
        None => false,
    }
}
