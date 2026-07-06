//! Configuration: loaded from `osmo-sync.toml`, with sane defaults for every
//! field so a missing or partial file still works.

use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Where synced videos land.
    pub dest_dir: PathBuf,

    /// Glob matched against volume names under `/Volumes` to find the camera.
    pub volume_glob: String,

    /// Subdirectory on the card to pull from (e.g. `DCIM`).
    pub source_subdir: String,

    /// Optional explicit source folder; skips volume auto-detection when set.
    pub source_dir: Option<PathBuf>,

    /// File extensions to sync (case-insensitive, without the dot).
    pub extensions: Vec<String>,

    /// true = copy every file directly into `dest_dir`; false = preserve the
    /// card's subfolder structure under `dest_dir`.
    pub flatten: bool,

    /// Delete files from the card after a verified successful copy.
    pub delete_after_sync: bool,

    /// When deleting, require a blake3 hash match (not just size) before
    /// removing the source file from the card.
    pub verify_before_delete: bool,

    /// Show a macOS notification on start/finish.
    pub notify: bool,

    /// Log file path. Rotated automatically when it grows large.
    pub log_file: PathBuf,
}

impl Default for Config {
    fn default() -> Self {
        let home = home_dir();
        Config {
            dest_dir: home.join("Movies/OsmoAction"),
            volume_glob: "OsmoAction*".to_string(),
            source_subdir: "DCIM".to_string(),
            source_dir: None,
            extensions: vec!["MP4".to_string()],
            flatten: true,
            delete_after_sync: false,
            verify_before_delete: true,
            notify: true,
            log_file: PathBuf::from("osmo-sync.log"),
        }
    }
}

impl Config {
    /// Load from `path`. A missing file yields all-defaults (not an error), so
    /// the binary is usable before the user writes a config.
    pub fn load(path: &Path) -> Result<Config> {
        if !path.exists() {
            return Ok(Config::default());
        }
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("reading config {}", path.display()))?;
        let mut cfg: Config = toml::from_str(&text)
            .with_context(|| format!("parsing config {}", path.display()))?;
        cfg.expand_paths();
        Ok(cfg)
    }

    /// Expand a leading `~` (and `~/…`) to `$HOME` on user-supplied paths, so a
    /// config can be portable across machines and users.
    fn expand_paths(&mut self) {
        self.dest_dir = expand_tilde(&self.dest_dir);
        self.log_file = expand_tilde(&self.log_file);
        if let Some(src) = self.source_dir.take() {
            self.source_dir = Some(expand_tilde(&src));
        }
    }

    /// Lower-cased extensions without dots, for case-insensitive matching.
    pub fn normalized_extensions(&self) -> Vec<String> {
        self.extensions
            .iter()
            .map(|e| e.trim_start_matches('.').to_ascii_lowercase())
            .collect()
    }
}

fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"))
}

/// Replace a leading `~` with `$HOME`. `~/Movies/x` → `/Users/you/Movies/x`.
/// A bare `~` becomes `$HOME`. Paths without a leading `~` are unchanged.
fn expand_tilde(path: &Path) -> PathBuf {
    let s = match path.to_str() {
        Some(s) => s,
        None => return path.to_path_buf(),
    };
    if s == "~" {
        return home_dir();
    }
    if let Some(rest) = s.strip_prefix("~/") {
        return home_dir().join(rest);
    }
    path.to_path_buf()
}
