# osmo-sync

Auto-copies videos off a DJI Osmo Action card into a local folder whenever you
plug the camera in. Event-driven via `launchd` — no background process, no
polling. A single static Rust binary that runs and exits.

## Autosync DJI Action camera videos when mounted to mac 

A `launchd` LaunchAgent watches `/Volumes`. macOS fires it whenever anything
mounts or unmounts. The job runs the `osmo-sync` binary, which:

1. Finds the camera (by volume name glob, or by detecting `DCIM/DJI_*.MP4`).
2. Copies matching files into your destination, skipping anything already synced.
3. Exits. Nothing stays resident.

Copy-only by default — the card is never modified unless you opt in.

## Requirements

- Rust toolchain (`cargo`). Install via <https://rustup.rs> or `brew install rust`.

## Install

```bash
git clone https://github.com/dmix/osmo-sync.git
cd osmo-sync
./install.sh
```

That builds the release binary, creates `osmo-sync.toml` (from the example),
installs the LaunchAgent, and loads it. Done — plug in the camera and videos
flow to `dest_dir`.

## Configure

Edit `osmo-sync.toml`. Key settings:

| Key                    | Default              | Meaning                                      |
|------------------------|----------------------|----------------------------------------------|
| `dest_dir`             | `~/Movies/OsmoAction`| Where videos land (`~` expands to home).     |
| `volume_glob`          | `OsmoAction*`        | Matches the mount name (handles ` 1`, `-2`). |
| `extensions`           | `["MP4"]`            | Array. Add `"JPG"`, `"LRF"` if wanted.       |
| `flatten`              | `true`               | All videos in one folder vs. keep structure. |
| `delete_after_sync`    | `false`              | Wipe card after verified copy. Off = safe.   |
| `verify_before_delete` | `true`               | blake3 hash match before any card delete.    |
| `notify`               | `true`               | macOS notification on start/finish.          |

Changes take effect on the next sync — no reload needed.

## Run manually / test

```bash
./target/release/osmo-sync --config ./osmo-sync.toml            # sync now
./target/release/osmo-sync --config ./osmo-sync.toml --dry-run  # preview only
./target/release/osmo-sync --source /Volumes/OsmoAction/DCIM    # explicit source
tail -f osmo-sync.log.*                                          # watch (daily-rotated)
```

## Uninstall

```bash
./uninstall.sh          # removes the agent; your videos stay put
```

## Notes

- **Copy method:** native `std::fs::copy` (macOS `fcopyfile`/clonefile) — no
  `rsync` dependency. Files are written to `<name>.part` then atomically
  renamed, so an interrupted transfer never leaves a half-written final file and
  is re-copied on the next run.
- **De-dup** is by filename + size, so re-plugging the card only copies new clips.
- **Delete safety:** with `delete_after_sync = true`, a file is removed from the
  card only after its blake3 hash matches the destination (`verify_before_delete`).
- **Single-instance lock** (flock) prevents overlapping runs if the card
  re-mounts fast.
- **Mount-name variability** is handled two ways: the `volume_glob` match, and a
  fallback that sniffs any volume containing `DCIM/DJI_*.MP4`.
- `.LRF` files are DJI low-res proxies — excluded by default (add `"LRF"` to
  `extensions` if you edit with proxies).
