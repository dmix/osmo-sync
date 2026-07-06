//! Single-instance guard via an advisory file lock (flock). If another
//! `osmo-sync` already holds the lock, `acquire` returns `None` and the caller
//! exits quietly — this prevents overlapping runs when a card re-mounts fast.

use anyhow::{Context, Result};
use fd_lock::RwLock;
use std::fs::File;
use std::path::PathBuf;

/// Holds the lock for the lifetime of the process. Dropping releases it (and
/// the OS releases it anyway if the process dies).
pub struct Guard {
    _guard: fd_lock::RwLockWriteGuard<'static, File>,
}

impl Guard {
    /// Try to acquire the lock. Returns `Ok(None)` if it's already held by
    /// another instance.
    pub fn acquire() -> Result<Option<Guard>> {
        let path: PathBuf = std::env::temp_dir().join("osmo-sync.lock");
        let file = File::create(&path)
            .with_context(|| format!("creating lock file {}", path.display()))?;

        // Leak the RwLock to obtain a 'static reference. This is a fire-and-exit
        // binary, so a single tiny intentional leak for the whole run is fine —
        // the lock (and fd) are reclaimed by the OS on exit.
        let lock: &'static mut RwLock<File> = Box::leak(Box::new(RwLock::new(file)));

        match lock.try_write() {
            Ok(guard) => Ok(Some(Guard { _guard: guard })),
            // Would-block => another instance holds it.
            Err(_) => Ok(None),
        }
    }
}
