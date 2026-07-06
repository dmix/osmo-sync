//! Copy, dedup, and (optionally) blake3-verified delete.
//!
//! Copy strategy: write to `<dest>.part`, then atomically `rename` to the final
//! name on success. An interrupted copy leaves a `.part` file that is re-copied
//! on the next run — the real filename only ever appears complete.

use crate::config::Config;
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use tracing::{info, warn};

#[derive(Debug, Default)]
pub struct Summary {
    pub copied: u64,
    pub skipped: u64,
    pub failed: u64,
    pub deleted: u64,
}

pub fn run(cfg: &Config, src: &Path, files: &[PathBuf], dry_run: bool) -> Result<Summary> {
    std::fs::create_dir_all(&cfg.dest_dir)
        .with_context(|| format!("creating dest dir {}", cfg.dest_dir.display()))?;

    let mut s = Summary::default();

    for f in files {
        if !f.is_file() {
            continue;
        }

        let dst = destination_path(cfg, src, f);

        // Skip if an identical-size copy already exists (fast dedup).
        if dst.exists() && same_size(f, &dst) {
            s.skipped += 1;
            continue;
        }

        if dry_run {
            info!("would copy: {}", display_name(f));
            s.copied += 1;
            continue;
        }

        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent).ok();
        }

        match copy_atomic(f, &dst) {
            Ok(()) => {
                s.copied += 1;
                info!("copied: {}", display_name(f));
                if cfg.delete_after_sync {
                    match verified_delete(cfg, f, &dst) {
                        Ok(true) => s.deleted += 1,
                        Ok(false) => warn!("kept on card (verify failed): {}", display_name(f)),
                        Err(e) => warn!("delete error for {}: {e:#}", display_name(f)),
                    }
                }
            }
            Err(e) => {
                s.failed += 1;
                warn!("FAILED {}: {e:#}", f.display());
            }
        }
    }

    Ok(s)
}

/// Compute the destination path honoring `flatten`.
fn destination_path(cfg: &Config, src: &Path, file: &Path) -> PathBuf {
    if cfg.flatten {
        let name = file.file_name().unwrap_or_default();
        cfg.dest_dir.join(name)
    } else {
        let rel = file.strip_prefix(src).unwrap_or(file);
        cfg.dest_dir.join(rel)
    }
}

/// Copy `src` → `dst` via a `.part` temp file then atomic rename. Preserves
/// mtime (best effort). `std::fs::copy` on macOS uses fcopyfile/clonefile.
fn copy_atomic(src: &Path, dst: &Path) -> Result<()> {
    let part = with_part_suffix(dst);
    // Clean any stale partial from a previous interrupted run.
    let _ = std::fs::remove_file(&part);

    std::fs::copy(src, &part)
        .with_context(|| format!("copying {} -> {}", src.display(), part.display()))?;

    // Best-effort mtime preservation to match rsync -t behavior.
    if let Ok(meta) = std::fs::metadata(src) {
        if let Ok(mtime) = meta.modified() {
            let _ = filetime_set(&part, mtime);
        }
    }

    std::fs::rename(&part, dst)
        .with_context(|| format!("finalizing {} -> {}", part.display(), dst.display()))?;
    Ok(())
}

/// Delete `src` from the card only after confirming the destination matches.
/// Uses blake3 when `verify_before_delete`, else size-only.
fn verified_delete(cfg: &Config, src: &Path, dst: &Path) -> Result<bool> {
    let ok = if cfg.verify_before_delete {
        hash_file(src)? == hash_file(dst)?
    } else {
        same_size(src, dst)
    };
    if ok {
        std::fs::remove_file(src)
            .with_context(|| format!("removing {}", src.display()))?;
        Ok(true)
    } else {
        Ok(false)
    }
}

fn hash_file(path: &Path) -> Result<blake3::Hash> {
    let mut hasher = blake3::Hasher::new();
    let mut file = std::fs::File::open(path)
        .with_context(|| format!("opening {} for hashing", path.display()))?;
    std::io::copy(&mut file, &mut hasher)
        .with_context(|| format!("hashing {}", path.display()))?;
    Ok(hasher.finalize())
}

fn same_size(a: &Path, b: &Path) -> bool {
    let sa = std::fs::metadata(a).map(|m| m.len()).ok();
    let sb = std::fs::metadata(b).map(|m| m.len()).ok();
    match (sa, sb) {
        (Some(x), Some(y)) => x == y,
        _ => false,
    }
}

fn with_part_suffix(dst: &Path) -> PathBuf {
    let mut name = dst.file_name().unwrap_or_default().to_os_string();
    name.push(".part");
    dst.with_file_name(name)
}

fn display_name(p: &Path) -> String {
    p.file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("?")
        .to_string()
}

/// Set a file's mtime without an extra dependency, using libc utimensat via
/// std where possible. We fall back to a no-op if unsupported.
fn filetime_set(path: &Path, mtime: std::time::SystemTime) -> std::io::Result<()> {
    use std::fs::OpenOptions;
    // std::fs::File::set_modified is stable since Rust 1.75.
    let f = OpenOptions::new().write(true).open(path)?;
    f.set_modified(mtime)
}
