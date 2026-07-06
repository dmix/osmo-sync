//! osmo-sync — copy videos off a DJI Osmo Action card into a local folder.
//!
//! Designed to be triggered by launchd (WatchPaths on /Volumes) whenever a
//! volume mounts, but safe to run by hand any time. If the camera is not
//! mounted it simply exits 0.

mod config;
mod lock;
mod notify;
mod scan;
mod sync;
mod volume;

use anyhow::Result;
use clap::Parser;
use config::Config;
use std::path::PathBuf;
use tracing::{info, warn};

/// Auto-copy videos off a DJI Osmo Action card.
#[derive(Parser, Debug)]
#[command(name = "osmo-sync", version, about)]
struct Args {
    /// Path to the TOML config file.
    #[arg(long, default_value = "osmo-sync.toml")]
    config: PathBuf,

    /// Override the source folder (skips volume auto-detection).
    #[arg(long)]
    source: Option<PathBuf>,

    /// Report what would be copied without copying anything.
    #[arg(long)]
    dry_run: bool,

    /// Force a run even if another instance holds the lock (rarely needed).
    #[arg(long)]
    force: bool,
}

fn main() {
    let args = Args::parse();
    match run(args) {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            eprintln!("osmo-sync: error: {e:#}");
            std::process::exit(1);
        }
    }
}

fn run(args: Args) -> Result<i32> {
    let mut cfg = Config::load(&args.config)?;
    if let Some(src) = args.source {
        cfg.source_dir = Some(src);
    }

    init_logging(&cfg);

    // Single-instance guard (skip when --force).
    let _guard = if args.force {
        None
    } else {
        match lock::Guard::acquire()? {
            Some(g) => Some(g),
            None => {
                info!("another sync is already running — exiting");
                return Ok(0);
            }
        }
    };

    let src = match volume::find_source(&cfg) {
        Some(s) => s,
        None => {
            info!("No camera volume mounted — nothing to do.");
            return Ok(0);
        }
    };
    info!("Found camera source: {}", src.display());
    info!(
        "Destination: {} (flatten={}, extensions={:?})",
        cfg.dest_dir.display(),
        cfg.flatten,
        cfg.extensions
    );

    let exts = cfg.normalized_extensions();
    let files = scan::collect_files(&src, &exts);
    let total = files.len();

    if total == 0 {
        info!("No matching files on card.");
        notify::send(cfg.notify, "Osmo Sync", "Card mounted — no new videos found.");
        return Ok(0);
    }

    info!("Scanning {total} file(s)…");
    notify::send(cfg.notify, "Osmo Sync", "Syncing videos from card…");

    let s = sync::run(&cfg, &src, &files, args.dry_run)?;

    let mut summary = format!("copied={} skipped={} failed={}", s.copied, s.skipped, s.failed);
    if cfg.delete_after_sync {
        summary.push_str(&format!(" deleted={}", s.deleted));
    }
    info!("Done. {summary}");
    if s.failed > 0 {
        warn!("{} file(s) failed to copy", s.failed);
    }

    let msg = if s.failed > 0 {
        format!("{} new, {} already synced, {} failed", s.copied, s.skipped, s.failed)
    } else {
        format!("{} new, {} already synced", s.copied, s.skipped)
    };
    notify::send(cfg.notify, "Osmo Sync — complete", &msg);

    Ok(0)
}

/// Log to both stderr (captured by launchd) and a rotating file.
fn init_logging(cfg: &Config) {
    use tracing_subscriber::fmt::time::ChronoLocal;
    use tracing_subscriber::fmt::writer::MakeWriterExt;

    let (dir, file_name) = split_log_path(&cfg.log_file);
    // Size-based rotation isn't built in; daily rotation keeps files bounded and
    // is the closest zero-dependency equivalent to the old 5 MB cap.
    let appender = tracing_appender::rolling::daily(dir, file_name);

    let timer = ChronoLocal::new("%Y-%m-%d %H:%M:%S".to_string());
    tracing_subscriber::fmt()
        .with_writer(appender.and(std::io::stderr))
        .with_timer(timer)
        .with_target(false)
        .with_ansi(false)
        .init();
}

fn split_log_path(path: &std::path::Path) -> (PathBuf, String) {
    let dir = path.parent().map(|p| p.to_path_buf()).filter(|p| !p.as_os_str().is_empty());
    let file = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("osmo-sync.log")
        .to_string();
    (dir.unwrap_or_else(|| PathBuf::from(".")), file)
}
